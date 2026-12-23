use image::{DynamicImage, ImageReader, codecs::jpeg::JpegEncoder};
use lopdf::{
    Document, Object, Stream,
    content::{Content, Operation},
    dictionary,
};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};
use tempfile::{Builder, TempPath};

const MAX_PDF_BYTES: u64 = 32 * 1024 * 1024;

pub(super) fn is_image(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "jpg" | "jpeg" | "png" | "bmp" | "webp"
    )
}

pub(super) fn combine(paths: &[PathBuf]) -> Result<TempPath, ()> {
    if !(2..=50).contains(&paths.len()) || paths.iter().any(|path| !is_image(path)) {
        return Err(());
    }
    let mut pdf = Document::with_version("1.4");
    let pages_id = pdf.new_object_id();
    let mut pages = Vec::with_capacity(paths.len());
    for path in paths {
        let bytes = fs::read(path).map_err(|_| ())?;
        if bytes.is_empty() || bytes.len() > MAX_PDF_BYTES as usize {
            return Err(());
        }
        let image = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|_| ())?
            .decode()
            .map_err(|_| ())?;
        let (width, height) = (image.width(), image.height());
        if width == 0 || height == 0 || width > 16_000 || height > 16_000 {
            return Err(());
        }
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, 88)
            .encode_image(&DynamicImage::ImageRgb8(image.to_rgb8()))
            .map_err(|_| ())?;
        let image_id = pdf.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Image",
                "Width" => width as i64, "Height" => height as i64,
                "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
                "Filter" => "DCTDecode",
            },
            jpeg,
        ));
        let (page_width, page_height) = (width as f32 * 72.0 / 200.0, height as f32 * 72.0 / 200.0);
        let content = Content {
            operations: vec![
                Operation::new("q", vec![]),
                Operation::new(
                    "cm",
                    vec![
                        page_width.into(),
                        0.into(),
                        0.into(),
                        page_height.into(),
                        0.into(),
                        0.into(),
                    ],
                ),
                Operation::new("Do", vec![Object::Name(b"Scan".to_vec())]),
                Operation::new("Q", vec![]),
            ],
        };
        let content_id = pdf.add_object(Stream::new(
            dictionary! {},
            content.encode().map_err(|_| ())?,
        ));
        let page_id = pdf.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), page_width.into(), page_height.into()],
            "Resources" => dictionary! { "XObject" => dictionary! { "Scan" => image_id } },
            "Contents" => content_id,
        });
        pages.push(page_id.into());
    }
    pdf.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => pages, "Count" => paths.len() as i64,
        }),
    );
    let root_id = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    pdf.trailer.set("Root", root_id);
    let file = Builder::new()
        .prefix("Ban scan ")
        .suffix(".pdf")
        .tempfile()
        .map_err(|_| ())?;
    let path = file.into_temp_path();
    pdf.save(&path).map_err(|_| ())?;
    if fs::metadata(&path).map_err(|_| ())?.len() > MAX_PDF_BYTES {
        return Err(());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combines_images_in_selected_order() {
        let dir = tempfile::tempdir().unwrap();
        let paths = (0..2)
            .map(|index| {
                let path = dir.path().join(format!("{index}.png"));
                DynamicImage::new_rgb8(20 + index, 30).save(&path).unwrap();
                path
            })
            .collect::<Vec<_>>();
        let output = combine(&paths).unwrap();
        let pdf = Document::load(&output).unwrap();
        assert_eq!(pdf.get_pages().len(), 2);
        assert!(fs::metadata(&output).unwrap().len() < MAX_PDF_BYTES);
    }

    #[test]
    #[ignore = "uses local scan samples and the packaged OCR readers"]
    fn reads_case_fields_across_real_scan_pages() {
        let Some(folder) = std::env::var_os("SO_XU_PHAT_SCAN_FOLDER") else {
            return;
        };
        let paths = ["088", "089"].map(|number| {
            PathBuf::from(&folder).join(format!("Scan2026-08-30_212214_{number}.jpg"))
        });
        let pdf = combine(&paths).unwrap();
        let result = crate::document_import::ReadJob::new().read(&pdf).unwrap();
        let documents =
            result.documents(Some(crate::domain::NumberedDocumentKind::SanctionDecision));
        assert!(documents.iter().any(|document| {
            document.location == "Trang 1–2"
                && document
                    .case_fields
                    .iter()
                    .any(|field| field.key == crate::document_import::Key::Fine)
        }));
    }
}
