use super::{
    DetectedDocument,
    extract::{self, Line},
};
use crate::domain::NumberedDocumentKind;
use image::{DynamicImage, ImageDecoder, ImageReader};
use pdfium_render::prelude::*;
use quick_xml::{Reader, events::Event};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_DOCX_XML: u64 = 16 * 1024 * 1024;
const MAX_PAGES: usize = 50;
const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;
const OCR_SIZE: u32 = 2_600;

pub(crate) struct ReviewFile {
    pub(crate) source: Arc<[u8]>,
    detected: Vec<DetectedDocument>,
    as_minutes: Vec<DetectedDocument>,
    as_decision: Vec<DetectedDocument>,
}

impl ReviewFile {
    pub(crate) fn documents(&self, hint: Option<NumberedDocumentKind>) -> &[DetectedDocument] {
        match hint {
            Some(NumberedDocumentKind::ViolationMinutes) if self.detected.is_empty() => {
                &self.as_minutes
            }
            Some(NumberedDocumentKind::SanctionDecision) if self.detected.is_empty() => {
                &self.as_decision
            }
            _ => &self.detected,
        }
    }
}

#[derive(Clone, Copy, Debug, thiserror::Error, PartialEq, Eq)]
pub(crate) enum ReadError {
    #[error("Định dạng này có thể đính kèm nhưng chưa hỗ trợ đọc thông tin.")]
    Unsupported,
    #[error("Không đọc được nội dung tệp. Kiểm tra tệp hoặc nhập thông tin thủ công.")]
    Invalid,
    #[error("PDF có mật khẩu. Hãy nhập thông tin thủ công hoặc chọn tệp đã mở khóa.")]
    Password,
    #[error("Thiếu bộ đọc PDF hoặc OCR tiếng Việt. Có thể tiếp tục nhập thủ công.")]
    MissingReader,
    #[error("Tài liệu vượt giới hạn xử lý. Hãy chọn tệp ngắn hơn hoặc nhập thủ công.")]
    Limit,
    #[error("Đã hết thời gian đọc tệp. Có thể tiếp tục nhập thủ công.")]
    Timeout,
    #[error("Đã bỏ qua đọc tệp.")]
    Cancelled,
}

#[derive(Clone)]
pub(crate) struct ReadJob(Arc<AtomicBool>);

impl ReadJob {
    pub(crate) fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    pub(crate) fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(crate) fn supported(path: &Path) -> bool {
        matches!(
            extension(path).as_str(),
            "docx" | "pdf" | "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "tif" | "tiff"
        )
    }

    pub(crate) fn read(&self, path: &Path) -> Result<ReviewFile, ReadError> {
        let deadline = Instant::now() + Duration::from_secs(120);
        self.check(deadline)?;
        let mut bytes = Vec::new();
        File::open(path)
            .map_err(|_| ReadError::Invalid)?
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| ReadError::Invalid)?;
        if bytes.is_empty() || bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(ReadError::Limit);
        }
        let (lines, paged) = match extension(path).as_str() {
            "docx" => (self.docx(&bytes, deadline)?, false),
            "pdf" => (self.pdf(&bytes, deadline)?, true),
            "tif" | "tiff" => (self.tiff(&bytes, deadline)?, true),
            _ if Self::supported(path) => {
                let image = decode_image(&bytes)?;
                let text = self.ocr(&image, deadline)?;
                (make_lines(&text, 1, true), true)
            }
            _ => return Err(ReadError::Unsupported),
        };
        let detected = extract::detect(&lines, None, paged);
        let (as_minutes, as_decision) = if detected.is_empty() {
            self.check(deadline)?;
            let minutes =
                extract::detect(&lines, Some(NumberedDocumentKind::ViolationMinutes), paged);
            self.check(deadline)?;
            let decision =
                extract::detect(&lines, Some(NumberedDocumentKind::SanctionDecision), paged);
            (minutes, decision)
        } else {
            (Vec::new(), Vec::new())
        };
        self.check(deadline)?;
        Ok(ReviewFile {
            source: bytes.into(),
            detected,
            as_minutes,
            as_decision,
        })
    }

    fn check(&self, deadline: Instant) -> Result<(), ReadError> {
        if self.0.load(Ordering::Relaxed) {
            Err(ReadError::Cancelled)
        } else if Instant::now() >= deadline {
            Err(ReadError::Timeout)
        } else {
            Ok(())
        }
    }

    fn docx(&self, bytes: &[u8], deadline: Instant) -> Result<Vec<Line>, ReadError> {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| ReadError::Invalid)?;
        let document = zip
            .by_name("word/document.xml")
            .map_err(|_| ReadError::Invalid)?;
        if document.size() > MAX_DOCX_XML {
            return Err(ReadError::Limit);
        }
        let mut xml = Vec::new();
        document
            .take(MAX_DOCX_XML + 1)
            .read_to_end(&mut xml)
            .map_err(|_| ReadError::Invalid)?;
        if xml.len() as u64 > MAX_DOCX_XML {
            return Err(ReadError::Limit);
        }
        let mut reader = Reader::from_reader(xml.as_slice());
        let mut lines = Vec::new();
        let mut paragraph = String::new();
        let mut paragraph_number = 0;
        let mut table_depth = 0usize;
        let mut table_cell = String::new();
        let mut table_row = Vec::new();
        let mut in_text = false;
        let mut total = 0;
        loop {
            self.check(deadline)?;
            match reader.read_event().map_err(|_| ReadError::Invalid)? {
                Event::Start(tag) => match tag.local_name().as_ref() {
                    b"t" => in_text = true,
                    b"tbl" => table_depth += 1,
                    _ => {}
                },
                Event::End(tag) => match tag.local_name().as_ref() {
                    b"t" => in_text = false,
                    b"p" if table_depth == 0 => {
                        paragraph_number += 1;
                        push_docx_line(&mut lines, &paragraph, paragraph_number);
                        paragraph.clear();
                    }
                    b"p" => {
                        if !table_cell.is_empty() && !paragraph.is_empty() {
                            table_cell.push(' ');
                        }
                        table_cell.push_str(&paragraph);
                        paragraph.clear();
                    }
                    b"tc" if table_depth == 1 => {
                        table_row.push(std::mem::take(&mut table_cell));
                    }
                    b"tr" if table_depth == 1 => {
                        paragraph_number += 1;
                        let text = if table_row.len() > 1
                            && !table_row[0].contains(':')
                            && !table_row[0].trim().is_empty()
                        {
                            format!("{}: {}", table_row[0], table_row[1..].join(" "))
                        } else {
                            table_row.join(" ")
                        };
                        push_docx_line(&mut lines, &text, paragraph_number);
                        table_row.clear();
                    }
                    b"tbl" => table_depth = table_depth.saturating_sub(1),
                    _ => {}
                },
                Event::Empty(tag)
                    if matches!(tag.local_name().as_ref(), b"tab" | b"br" | b"cr") =>
                {
                    paragraph.push(' ')
                }
                Event::Text(text) if in_text => {
                    let text = text.decode().map_err(|_| ReadError::Invalid)?;
                    total += text.len();
                    if total > MAX_TEXT_BYTES {
                        return Err(ReadError::Limit);
                    }
                    paragraph.push_str(&text);
                }
                Event::GeneralRef(reference) if in_text => {
                    if let Some(ch) = reference
                        .resolve_char_ref()
                        .map_err(|_| ReadError::Invalid)?
                    {
                        paragraph.push(ch);
                    } else {
                        let name = reference.decode().map_err(|_| ReadError::Invalid)?;
                        let value = quick_xml::escape::resolve_predefined_entity(&name)
                            .ok_or(ReadError::Invalid)?;
                        paragraph.push_str(value);
                    }
                    total += 4;
                    if total > MAX_TEXT_BYTES {
                        return Err(ReadError::Limit);
                    }
                }
                Event::DocType(_) => return Err(ReadError::Invalid),
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(lines)
    }

    fn pdf(&self, bytes: &[u8], deadline: Instant) -> Result<Vec<Line>, ReadError> {
        static PDFIUM: LazyLock<Result<Pdfium, ReadError>> = LazyLock::new(|| {
            Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path(&runtime_dir()))
                .map(Pdfium::new)
                .map_err(|_| ReadError::MissingReader)
        });
        let engine = PDFIUM.as_ref().map_err(|error| *error)?;
        let document =
            engine
                .load_pdf_from_byte_slice(bytes, None)
                .map_err(|error| match error {
                    PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
                        ReadError::Password
                    }
                    _ => ReadError::Invalid,
                })?;
        if document.pages().len() as usize > MAX_PAGES {
            return Err(ReadError::Limit);
        }
        let mut lines = Vec::new();
        let mut total = 0;
        for (index, page) in document.pages().iter().enumerate() {
            self.check(deadline)?;
            let text = page.text().map(|text| text.all()).unwrap_or_default();
            let (text, from_ocr) = if usable_pdf_text(&text) {
                (text, false)
            } else {
                let bitmap = page
                    .render_with_config(
                        &PdfRenderConfig::new()
                            .set_target_width(OCR_SIZE as i32)
                            .set_maximum_width(OCR_SIZE as i32)
                            .set_maximum_height(OCR_SIZE as i32),
                    )
                    .map_err(|_| ReadError::Invalid)?;
                (
                    self.ocr(
                        &bitmap.as_image().map_err(|_| ReadError::Invalid)?,
                        deadline,
                    )?,
                    true,
                )
            };
            total += text.len();
            if total > MAX_TEXT_BYTES {
                return Err(ReadError::Limit);
            }
            lines.extend(make_lines(&text, index + 1, from_ocr));
        }
        Ok(lines)
    }

    fn tiff(&self, bytes: &[u8], deadline: Instant) -> Result<Vec<Line>, ReadError> {
        use tiff::decoder::Decoder;
        let mut decoder = Decoder::new(Cursor::new(bytes)).map_err(|_| ReadError::Invalid)?;
        if !decoder.more_images() {
            return Ok(make_lines(
                &self.ocr(&decode_image(bytes)?, deadline)?,
                1,
                true,
            ));
        }
        let mut lines = Vec::new();
        let mut total = 0;
        for page in 1..=MAX_PAGES {
            self.check(deadline)?;
            let image = tiff_page(&mut decoder)?;
            let text = self.ocr(&image, deadline)?;
            total += text.len();
            if total > MAX_TEXT_BYTES {
                return Err(ReadError::Limit);
            }
            lines.extend(make_lines(&text, page, true));
            if !decoder.more_images() {
                return Ok(lines);
            }
            decoder.next_image().map_err(|_| ReadError::Invalid)?;
        }
        Err(ReadError::Limit)
    }

    fn ocr(&self, image: &DynamicImage, deadline: Instant) -> Result<String, ReadError> {
        self.check(deadline)?;
        let runtime = runtime_dir();
        let bundled = runtime.join(if cfg!(windows) {
            "tesseract.exe"
        } else {
            "tesseract"
        });
        let mut command = if bundled.is_file() {
            let mut command = Command::new(bundled);
            command.arg("--tessdata-dir").arg(runtime.join("tessdata"));
            command
        } else if cfg!(debug_assertions) {
            Command::new("tesseract")
        } else {
            return Err(ReadError::MissingReader);
        };
        let temp = tempfile::tempdir().map_err(|_| ReadError::Invalid)?;
        let input = temp.path().join("page.png");
        let output = temp.path().join("text");
        let gray = image.thumbnail(OCR_SIZE, OCR_SIZE).into_luma8();
        gray.save(&input).map_err(|_| ReadError::Invalid)?;
        command
            .args(["-l", "vie", "--psm", "3", "--dpi", "300"])
            .arg(&input)
            .arg(&output)
            .env("OMP_THREAD_LIMIT", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command.spawn().map_err(|_| ReadError::MissingReader)?;
        loop {
            if let Err(error) = self.check(deadline) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) => return Err(ReadError::MissingReader),
                Ok(None) => thread::sleep(Duration::from_millis(35)),
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(ReadError::Invalid);
                }
            }
        }
        let mut result = String::new();
        File::open(output.with_extension("txt"))
            .map_err(|_| ReadError::Invalid)?
            .take(MAX_TEXT_BYTES as u64 + 1)
            .read_to_string(&mut result)
            .map_err(|_| ReadError::Invalid)?;
        if result.len() > MAX_TEXT_BYTES {
            return Err(ReadError::Limit);
        }
        Ok(result)
    }
}

fn usable_pdf_text(text: &str) -> bool {
    // Some scanners substitute ASCII '?' for Vietnamese letters in the hidden
    // text layer. Count word-internal damage, ignoring ordinary punctuation.
    let mut letters = 0;
    let mut replacements = 0;
    let mut damaged = 0;
    let mut previous_letter = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        letters += usize::from(ch.is_alphanumeric());
        replacements += usize::from(ch == '\u{fffd}');
        if ch == '?' && previous_letter && chars.peek().is_some_and(|c| c.is_alphabetic()) {
            damaged += 1;
        }
        previous_letter = ch.is_alphabetic();
    }
    letters >= 40 && replacements < 5 && !(damaged >= 2 && damaged * 100 >= letters)
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn runtime_dir() -> PathBuf {
    if cfg!(debug_assertions)
        && let Some(path) = std::env::var_os("SO_XU_PHAT_OCR_DIR")
    {
        return PathBuf::from(path);
    }
    if let Ok(executable) = std::env::current_exe()
        && let Some(directory) = executable.parent()
    {
        let resources = directory.join("../Resources/ocr");
        if cfg!(target_os = "macos") && resources.is_dir() {
            return resources;
        }
        let adjacent = directory.join("ocr");
        if adjacent.is_dir() {
            return adjacent;
        }
    }
    if cfg!(debug_assertions) {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/ocr")
    } else {
        std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|parent| parent.join("ocr")))
            .unwrap_or_else(|| PathBuf::from("ocr"))
    }
}

fn decode_image(bytes: &[u8]) -> Result<DynamicImage, ReadError> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ReadError::Invalid)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(12_000);
    limits.max_image_height = Some(12_000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| ReadError::Invalid)?;
    let orientation = decoder.orientation().map_err(|_| ReadError::Invalid)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > 25_000_000 {
        return Err(ReadError::Limit);
    }
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| ReadError::Invalid)?;
    image.apply_orientation(orientation);
    Ok(image)
}

fn tiff_page(
    decoder: &mut tiff::decoder::Decoder<Cursor<&[u8]>>,
) -> Result<DynamicImage, ReadError> {
    use tiff::{ColorType, decoder::DecodingResult, tags::Tag};

    let (width, height) = decoder.dimensions().map_err(|_| ReadError::Invalid)?;
    if u64::from(width) * u64::from(height) > 25_000_000 || width > 12_000 || height > 12_000 {
        return Err(ReadError::Limit);
    }
    let encoding = decoder.colortype().map_err(|_| ReadError::Invalid)?;
    let orientation = decoder
        .find_tag_unsigned::<u8>(Tag::Orientation)
        .map_err(|_| ReadError::Invalid)?
        .and_then(image::metadata::Orientation::from_exif);
    let data = decoder.read_image().map_err(|_| ReadError::Invalid)?;
    let channels = match encoding {
        ColorType::Gray(_) => 1,
        ColorType::GrayA(_) => 2,
        ColorType::RGB(_) => 3,
        ColorType::RGBA(_) | ColorType::CMYK(_) => 4,
        _ => return Err(ReadError::Invalid),
    };
    let gray = |pixel: &[u8]| match encoding {
        ColorType::CMYK(_) => {
            let ink = (u32::from(pixel[0]) + u32::from(pixel[1]) + u32::from(pixel[2])) / 3;
            ((255 - ink) * (255 - u32::from(pixel[3])) / 255) as u8
        }
        ColorType::RGB(_) | ColorType::RGBA(_) => {
            ((u32::from(pixel[0]) * 299 + u32::from(pixel[1]) * 587 + u32::from(pixel[2]) * 114)
                / 1000) as u8
        }
        _ => pixel[0],
    };
    let pixels = match data {
        DecodingResult::U8(data) if encoding == ColorType::Gray(1) => data
            .chunks_exact(width.div_ceil(8) as usize)
            .flat_map(|row| {
                (0..width as usize)
                    .map(move |column| ((row[column / 8] >> (7 - column % 8)) & 1) * 255)
            })
            .collect(),
        DecodingResult::U8(data) => data.chunks_exact(channels).map(gray).collect(),
        DecodingResult::U16(data) => data
            .chunks_exact(channels)
            .map(|pixel| {
                let mut bytes = [0; 4];
                for (byte, value) in bytes.iter_mut().zip(pixel) {
                    *byte = (value >> 8) as u8;
                }
                gray(&bytes)
            })
            .collect(),
        _ => return Err(ReadError::Invalid),
    };
    let image = image::GrayImage::from_raw(width, height, pixels).ok_or(ReadError::Invalid)?;
    let mut image = DynamicImage::ImageLuma8(image);
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    Ok(image)
}

fn make_lines(text: &str, page: usize, ocr: bool) -> Vec<Line> {
    let source = format!("Trang {page}");
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|text| Line {
            text: text.trim().to_owned(),
            source: source.clone(),
            page,
            ocr,
        })
        .collect()
}

fn push_docx_line(lines: &mut Vec<Line>, text: &str, number: usize) {
    if !text.trim().is_empty() {
        lines.push(Line {
            text: text.trim().to_owned(),
            source: format!("Đoạn {number}"),
            page: 1,
            ocr: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::usable_pdf_text;

    #[test]
    fn pdf_text_requires_readable_words() {
        assert!(!usable_pdf_text(
            "Di?m c, kho?n 7, Di?u 32, Nghi dinh s? 168/2024/ND-CP ngày 26/12/2024"
        ));
        assert!(!usable_pdf_text("Số: 01"));
        assert!(!usable_pdf_text(
            "Quyết định xử phạt vi phạm hành chính đối với tổ chức �����"
        ));
        assert!(usable_pdf_text(
            "Điểm c, khoản 7, Điều 32, Nghị định số 168/2024/NĐ-CP ngày 26/12/2024"
        ));
        assert!(usable_pdf_text(
            "Người ký là ai? Địa chỉ trụ sở ở đâu? Có giấy chứng nhận không?"
        ));
    }
}
