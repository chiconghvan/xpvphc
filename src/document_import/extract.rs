use super::{Candidate, DATE_PATTERN, DetectedDocument, Key, date, fine};
use crate::domain::{NumberedDocumentKind as Kind, SanctionKind, accent_fold, lookup_key};
use regex::Regex;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone)]
pub(super) struct Line {
    pub text: String,
    pub source: String,
    pub page: usize,
    pub ocr: bool,
}

pub(super) fn detect(lines: &[Line], hint: Option<Kind>, paged: bool) -> Vec<DetectedDocument> {
    let mut boundaries = Vec::new();
    let mut first_on_page = 0;
    for (index, line) in lines.iter().enumerate() {
        if index > 0 && lines[index - 1].page != line.page {
            first_on_page = index;
        }
        let text = lookup_key(&line.text);
        let subtitle = (text == "quyet dinh" && (!paged || index - first_on_page < 15))
            .then(|| lines.get(index + 1))
            .flatten()
            .filter(|next| next.page == line.page)
            .map(|next| lookup_key(&next.text));
        let sanction_subtitle = subtitle
            .as_ref()
            .is_some_and(|text| text.starts_with("xu phat vi pham"));
        if let Some(kind) =
            heading_key(&text).or(sanction_subtitle.then_some(Kind::SanctionDecision))
        {
            boundaries.push((index, Some(kind)));
        } else if subtitle.as_deref().is_some_and(other_decision_subtitle)
            || (!paged || index - first_on_page < 15) && other_header(&line.text, &text)
        {
            boundaries.push((index, None));
        }
    }
    if boundaries.is_empty() {
        boundaries.extend(
            hint.filter(|kind| super::supported_kind(*kind))
                .map(|kind| (0, Some(kind))),
        );
    }
    let mut documents: Vec<_> = boundaries
        .iter()
        .enumerate()
        .filter_map(|(index, &(heading_index, kind))| {
            let kind = kind?;
            let start = if paged {
                let page = lines.get(heading_index)?.page;
                let same_page = index > 0 && lines[boundaries[index - 1].0].page == page;
                if same_page {
                    heading_index
                } else {
                    lines[..heading_index].partition_point(|line| line.page < page)
                }
            } else if index == 0 {
                0
            } else {
                heading_index
            };
            let end = boundaries.get(index + 1).map_or(lines.len(), |&(next, _)| {
                if paged && lines[next].page > lines[heading_index].page {
                    lines[..next].partition_point(|line| line.page < lines[next].page)
                } else {
                    next
                }
            });
            let span = lines.get(start..end)?;
            let first = span.first()?;
            let last = span.last()?;
            let location = match (paged, first.page == last.page, first.source == last.source) {
                (true, true, _) => format!("Trang {}", first.page),
                (true, false, _) => format!("Trang {}–{}", first.page, last.page),
                (false, _, true) => first.source.clone(),
                _ => format!("{} – {}", first.source, last.source),
            };
            let mut doc = collect(span, heading_index.saturating_sub(start), kind);
            doc.location = location;
            doc.has_fields().then_some(doc)
        })
        .collect();
    flag_conflicting_violation_fields(&mut documents);
    documents
}

fn flag_conflicting_violation_fields(documents: &mut [DetectedDocument]) {
    let identities: Vec<Vec<_>> = documents
        .iter()
        .map(|document| {
            document
                .parties
                .iter()
                .filter_map(|fields| {
                    let values = fields
                        .iter()
                        .filter(|field| {
                            !fields
                                .iter()
                                .any(|other| other.key == field.key && other.value != field.value)
                        })
                        .map(|field| (field.key, field.value.clone()))
                        .collect();
                    super::identity(&values)
                })
                .collect()
        })
        .collect();
    for right in 1..documents.len() {
        let (left, current) = documents.split_at_mut(right);
        let current = &mut current[0];
        for (index, other) in left.iter_mut().enumerate() {
            if other.kind == current.kind
                || !identities[index]
                    .iter()
                    .any(|id| identities[right].contains(id))
            {
                continue;
            }
            for field in current.case_fields.iter_mut().filter(|f| {
                matches!(
                    f.key,
                    Key::ViolationStart | Key::ViolationEnd | Key::ViolationLocation
                )
            }) {
                for alternative in other.case_fields.iter_mut().filter(|f| f.key == field.key) {
                    if lookup_key(&field.value) != lookup_key(&alternative.value) {
                        field.uncertain = true;
                        alternative.uncertain = true;
                    }
                }
            }
        }
    }
}

fn heading_key(text: &str) -> Option<Kind> {
    let text = text.trim_matches(|c: char| !c.is_alphanumeric());
    if text == "bien ban vi pham hanh chinh"
        || text == "bien ban ve vi pham hanh chinh"
        || text.starts_with("bien ban vi pham hanh chinh ve ")
    {
        Some(Kind::ViolationMinutes)
    } else if text == "quyet dinh xu phat"
        || text == "quyet dinh xu phat vi pham hanh chinh"
        || text.starts_with("quyet dinh xu phat vi pham hanh chinh ve ")
    {
        Some(Kind::SanctionDecision)
    } else {
        None
    }
}

fn other_decision_subtitle(text: &str) -> bool {
    let text = text.strip_prefix("ve viec ").unwrap_or(text);
    [
        "tam giu",
        "gia han tam giu",
        "giao quyen",
        "cuong che",
        "tich thu",
    ]
    .iter()
    .any(|prefix| {
        text == *prefix
            || text
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with(' '))
    })
}

fn other_header(original: &str, folded: &str) -> bool {
    let letters = original.chars().filter(|c| c.is_alphabetic());
    let (upper, total) = letters.fold((0, 0), |(upper, total), ch| {
        (upper + usize::from(ch.is_uppercase()), total + 1)
    });
    if total == 0 || upper * 4 < total * 3 {
        return false;
    }
    let folded = folded.trim_end_matches([':', '.']);
    [
        "bien ban lam viec",
        "bien ban kiem tra",
        "bien ban giao nhan",
        "bien ban xac minh",
        "bien ban giai trinh",
        "bien ban tam giu",
        "quyet dinh giao quyen",
        "quyet dinh tam giu",
        "quyet dinh cuong che",
        "quyet dinh gia han",
        "to trinh",
        "bao cao",
        "thong bao",
        "don giai trinh",
    ]
    .iter()
    .any(|heading| {
        folded == *heading
            || folded
                .strip_prefix(heading)
                .is_some_and(|suffix| suffix.starts_with(" ve "))
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Other,
    Writer,
    Party,
    Facts,
    Signature,
}

#[derive(Clone, Copy)]
struct Label {
    pattern: &'static str,
    key: Key,
    role: Option<Role>,
}

impl Label {
    const fn in_role(pattern: &'static str, key: Key, role: Role) -> Self {
        Self {
            pattern,
            key,
            role: Some(role),
        }
    }
    const fn anywhere(pattern: &'static str, key: Key) -> Self {
        Self {
            pattern,
            key,
            role: None,
        }
    }
}

use Key::*;
use Role::*;

const LABELS: &[Label] = &[
    Label::in_role(
        r"ho va ten|ho ten|ten cua ca nhan|ten ca nhan",
        PersonName,
        Party,
    ),
    Label::in_role(
        r"ngay(?:\s*,?\s*thang\s*,?\s*nam)?\s*sinh|ngay\s*,\s*thang\s*,\s*[a-z]{2,4}\s*sinh|nam\s*sinh|sinh ngay",
        BirthDate,
        Party,
    ),
    Label::in_role(r"gioi tinh", Gender, Party),
    Label::in_role(r"ngay cap(?: cccd)?|cap ngay", IdentityIssuedOn, Party),
    Label::in_role(r"noi cap(?: cccd)?", IdentityIssuer, Party),
    Label::in_role(
        r"(?:so )?(?:the )?(?:c[ce]cd|can cuoc(?: cong dan)?|dinh danh ca nhan)(?: *[/⁄]? *(?:cccd|cmnd|ho chieu|the can cuoc))* *(?:so)?|so cec",
        Identity,
        Party,
    ),
    Label::in_role(
        r"dia chi thuong tru|noi thuong tru|ho khau thuong tru",
        PermanentAddress,
        Party,
    ),
    Label::in_role(
        r"noi o hien tai|cho o hien nay|noi cu tru|dia chi",
        PersonAddress,
        Party,
    ),
    Label::in_role(
        r"ten cua to chuc|ten to chuc|ten doanh nghiep",
        OrganizationName,
        Party,
    ),
    Label::in_role(r"ma so doanh nghiep|ma so thue", EnterpriseNumber, Party),
    Label::in_role(
        r"so (?:gcn|giay chung nhan) dang ky(?: dau tu/dn hoac gp thanh lap/[dð]{1,2}k hoat dong| doanh nghiep| kinh doanh)?|so dang ky",
        RegistrationNumber,
        Party,
    ),
    Label::in_role(
        r"dia chi tru so(?: chinh)?|tru so chinh",
        Headquarters,
        Party,
    ),
    Label::in_role(
        r"(?:ho va ten )?nguoi dai dien(?: theo phap luat)?(?: cua to chuc)?",
        Representative,
        Party,
    ),
    Label::in_role(
        r"chuc danh(?: nguoi dai dien)?|chuc vu nguoi dai dien",
        RepresentativeTitle,
        Party,
    ),
    Label::in_role(
        r"ho va ten|ho ten|nguoi lap (?:bien ban|bb)|nguoi co tham quyen lap bien ban",
        Key::Maker,
        Role::Writer,
    ),
    Label::anywhere(
        r"(?:(?:da )?co (?:cac )?|da thuc hien(?: cac)? |cac )?hanh vi vi pham(?: hanh chinh)?(?: sau day| nhu sau)?|noi dung vi pham",
        Behavior,
    ),
    Label::anywhere(r"ngay bat dau vi pham", ViolationStart),
    Label::anywhere(r"ngay ket thuc vi pham", ViolationEnd),
    Label::anywhere(
        r"ngay vi pham|thoi diem vi pham|thoi gian vi pham",
        ViolationStart,
    ),
    Label::anywhere(
        r"dia diem (?:xay ra )?vi pham|noi xay ra vi pham",
        ViolationLocation,
    ),
    Label::anywhere(r"dia diem lap (?:bien ban|bb)", MinutesLocation),
    Label::anywhere(r"nguoi ky(?: quyet dinh)?", Signer),
    Label::in_role(r"chuc vu|chuc danh", SignerTitle, Signature),
    Label::anywhere(r"can cu phap ly|van ban lam can cu", LegalDocument),
    Label::anywhere(
        r"quy dinh tai|diem,? khoan,? dieu|dieu,? khoan,? diem",
        Provision,
    ),
    Label::anywhere(r"hinh thuc xu phat chinh", Sanction),
    Label::anywhere(r"muc (?:phat tien|tien phat)|so tien phat|phat tien", Fine),
];

static COMPILED_LABELS: LazyLock<regex::RegexSet> = LazyLock::new(|| {
    regex::RegexSet::new(
        LABELS
            .iter()
            .map(|label| format!("^(?:{})$", label.pattern)),
    )
    .unwrap()
});
static ANCHORS: LazyLock<Regex> = LazyLock::new(|| {
    let joined = LABELS
        .iter()
        .map(|label| label.pattern)
        .collect::<Vec<_>>()
        .join("|");
    Regex::new(&format!(
        r#"\b(?P<label>{joined})\b(?:>[a-z0-9]|[>"“”’'?*)\s]|\([*x0-9]+\))*[:：]"#
    ))
    .unwrap()
});
static NUMBERED_SECTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:dieu\s+)?[0-9]{1,2}[.)]").unwrap());
static FINE_AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:^|[:\s])([0-9]{1,3}(?:[., ][0-9]{3})+|[0-9]+)\s*(?:đồng|vnd|đ)\b").unwrap()
});
static FINE_LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\d{1,2}[.)]\s*)?(?:[+*\-]\s*)?(?:phat tien|muc phat tien)\b").unwrap()
});
static STATED_AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"\b(?:so tien|muc tien phat)\s*[:.]?\s*([0-9]{1,3}(?:[., ][0-9]{3})+|[0-9]+)(?:\s*(?:dong|vnd|d)\b|[a-z]?\s*\()"
).unwrap()
});
// A short OCR label and an explicit amount with currency can follow the main penalty on its next line.
static AMOUNT_CONTINUATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:(?:[a-z]{1,6}\s+)?[a-z]{1,6}\s*:\s*)?[0-9]").unwrap());
static OTHER_SANCTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\d{1,2}[.)]\s*)?(?:[+*\-]\s*)?(?:[a-z]\)\s*)?(?:hinh thuc xu phat bo sung|bien phap khac phuc hau qua|dieu (?:[2-9]|[1-9][0-9])\s*[.:])").unwrap()
});

struct Folded {
    value: String,
    offsets: Vec<usize>,
}

impl Folded {
    fn new(text: &str) -> Self {
        let mut value = String::new();
        let mut offsets = Vec::new();
        for (offset, ch) in text.char_indices() {
            if ch.is_ascii() {
                offsets.push(offset);
                value.push(ch.to_ascii_lowercase());
                continue;
            }
            let part = accent_fold(ch.encode_utf8(&mut [0; 4]));
            offsets.extend(std::iter::repeat_n(offset, part.len()));
            value.push_str(&part);
        }
        offsets.push(text.len());
        Self { value, offsets }
    }
}

fn transition(folded: &str, role: Role) -> Role {
    if folded.contains("nguoi co tham quyen lap bien ban")
        && role == Other
        && folded.split_whitespace().count() <= 12
        || folded.starts_with("chung toi gom")
    {
        Writer
    } else if folded.starts_with("tien hanh lap bien")
        && folded.contains("hanh chinh")
        && (folded.contains("doi voi") || folded.contains("to chuc") || folded.contains("ong (ba)"))
        || folded.contains("tien hanh lap bien ban vi pham hanh chinh doi voi")
        || folded.contains("xu phat vi pham hanh chinh doi voi")
        || folded.contains("xu phat doi voi")
        || folded.contains("vi pham hanh chinh doi voi") && folded.contains("co ten")
    {
        Party
    } else if folded.contains("voi su chung kien")
        || folded.contains("nguoi phien dich")
        || folded.contains("chung kien")
            && folded.trim_end().ends_with(':')
            && (NUMBERED_SECTION.is_match(folded) || folded.starts_with("nguoi chung kien"))
    {
        Other
    } else if folded.contains("hanh vi vi pham") || folded.starts_with("dieu 2") {
        Facts
    } else if folded.starts_with("nguoi ky")
        || folded.starts_with("tm.")
        || folded.starts_with("kt.")
        || folded == "chu tich"
    {
        Signature
    } else {
        role
    }
}

struct BehaviorText<'a> {
    first: &'a Line,
    last: &'a Line,
    value: String,
    lines: usize,
}

impl BehaviorText<'_> {
    fn finish(self, fields: &mut Vec<Candidate>) {
        let source = if self.first.source == self.last.source {
            self.first.source.clone()
        } else {
            format!("{} – {}", self.first.source, self.last.source)
        };
        let line = Line {
            source,
            ..self.first.clone()
        };
        collect_violation_facts(&self.value, &line, fields);
        if self.first.ocr
            && let Some(quote) = quoted_behavior(&self.value)
        {
            static PROCEDURE: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"\b(?:thu|thủ) tục đôi (chứng nhận|giấy phép)\b").unwrap()
            });
            let value = PROCEDURE.replace_all(&quote, "thủ tục đổi $1");
            add(fields, Behavior, &value, &line, true);
            return;
        }
        add(fields, Behavior, &self.value, &line, self.lines > 1);
    }
}

fn collect_violation_facts(text: &str, line: &Line, fields: &mut Vec<Candidate>) {
    // A date is a candidate only when the opening describes the incident
    // or the text explicitly ties the date to the offence.
    static LEADING_MARKER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(?:[^a-z0-9]+|[0-9]{1,2}[.)]\s*)+").unwrap());
    static PERIOD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"^\s*(?:trong khoang thoi gian\s+)?tu\s+(?:ngay\s+)?(?P<start>{DATE_PATTERN})\s*(?:den|toi|[-–])\s*(?:ngay\s+)?(?P<end>{DATE_PATTERN})"
        )).unwrap()
    });
    static INCIDENT_TIME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"^\s*(?:(?:vao|khoang|hoi|luc)\s+)*(?:\d{{1,2}}\s*(?:gio|h)\s*(?:\d{{1,2}}(?:\s*phut)?)?\s*[,;]?\s*)?ngay\s+(?P<date>{DATE_PATTERN})"
        )).unwrap()
    });
    static EXPLICIT_TIME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:hanh vi )?vi pham(?: hanh chinh)? (?:xay ra|duoc thuc hien)\s*").unwrap()
    });
    static HISTORICAL_DATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:doi ten|thay doi (?:ten|thong tin)|(?:duoc )?cap (?:ngay|giay)|(?:sinh|sn) ngay|dang ky thay doi)\b").unwrap()
    });
    static LOCATION_CUE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:(?:vi pham|hanh vi)(?: hanh chinh)? (?:xay ra|duoc thuc hien)|trong khi tham gia giao thong|co hanh vi [^.;]{1,220}?)\s+tai\s+").unwrap()
    });
    static LOCATION_AFTER_DATE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s*,?\s*tai\s+").unwrap());
    static LOCATION_END: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"[.;!?][\s”"']|[,;]\s*(?:ong|ba|vao|luc|khoang|ngay)\s+|\s+(?:tai thoi diem|vao thoi diem|quy dinh tai|voi hanh vi|thuoc truong hop)\b"#).unwrap()
    });

    let narrative = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let folded = Folded::new(&narrative);
    let original =
        |start: usize, end: usize| &narrative[folded.offsets[start]..folded.offsets[end]];
    let evidence = |start, end| Line {
        text: original(start, end).trim().to_owned(),
        ..line.clone()
    };
    let leading = LEADING_MARKER.find(&folded.value).map_or(0, |m| m.end());
    let explicit = EXPLICIT_TIME.find_iter(&folded.value).find(|cue| {
        let tail = &folded.value[cue.end()..];
        INCIDENT_TIME.is_match(tail) || PERIOD.is_match(tail)
    });
    let timing = explicit.as_ref().map_or(leading, |m| m.end());
    let description = &folded.value[timing..];
    let mut location_after_date = None;
    if let Some(period) = PERIOD.captures(description) {
        let start = &period["start"];
        let end = &period["end"];
        if date(start)
            .zip(date(end))
            .is_some_and(|(start, end)| start <= end)
        {
            let source = evidence(0, timing + period.get(0).unwrap().end());
            add(fields, ViolationStart, start, &source, true);
            add(fields, ViolationEnd, end, &source, true);
            let end = timing + period.get(0).unwrap().end();
            location_after_date = LOCATION_AFTER_DATE
                .find(&folded.value[end..])
                .map(|m| (timing, end + m.end()));
        }
    } else if let Some(incident) = INCIDENT_TIME.captures(description) {
        let end = timing + incident.get(0).unwrap().end();
        // Check only the first clause after the date. Later context may
        // contain identity, registration, or other unrelated dates.
        let clause = folded.value[end..].split([';', '.']).next().unwrap_or("");
        let clause: String = clause.chars().take(200).collect();
        let action_clause = clause.split("co hanh vi").next().unwrap_or("");
        if (explicit.is_some() || !HISTORICAL_DATE.is_match(action_clause))
            && date(&incident["date"]).is_some()
        {
            let evidence_end = narrative.len().min(folded.offsets[end] + 180);
            let evidence_end = narrative.floor_char_boundary(evidence_end);
            let source = Line {
                text: narrative[..evidence_end].to_owned(),
                ..line.clone()
            };
            add(fields, ViolationStart, &incident["date"], &source, true);
            location_after_date = LOCATION_AFTER_DATE
                .find(&folded.value[end..])
                .map(|m| (timing, end + m.end()));
        }
    }

    let cues = LOCATION_CUE
        .find_iter(&folded.value)
        .filter(|cue| {
            !["quy dinh tai", "can cu tai", "phat hien tai", "tru tai"]
                .iter()
                .any(|prefix| cue.as_str().trim_end().ends_with(prefix))
        })
        .map(|cue| (cue.start(), cue.end()))
        .chain(location_after_date);
    for (cue_start, cue_end) in cues {
        let suffix = &folded.value[cue_end..];
        let end = LOCATION_END
            .find(suffix)
            .map_or(suffix.len(), |m| m.start());
        let location = original(cue_end, cue_end + end);
        let citation = ["khoan ", "dieu ", "nghi dinh ", "thong tu ", "van ban "]
            .iter()
            .any(|prefix| suffix.starts_with(prefix));
        if !citation && location.chars().count() <= 240 {
            let source = evidence(cue_start, cue_end + end);
            add(fields, ViolationLocation, location, &source, true);
        }
    }
}

fn collect_discovery_date(lines: &[Line], fields: &mut Vec<Candidate>) {
    static DISCOVERED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            r"\b(?:hanh vi )?vi pham(?: hanh chinh)? duoc phat hien (?:vao )?(?:(?:hoi |luc )?[0-9]{{1,2}} gio(?: [0-9]{{1,2}} phut)?,? )?ngay\s+(?P<date>{DATE_PATTERN})"
        )).unwrap()
    });
    if fields.iter().any(|field| field.key == ViolationStart) {
        return;
    }
    for line in lines {
        let folded = lookup_key(&line.text);
        if let Some(candidate) = DISCOVERED
            .captures(&folded)
            .filter(|c| date(&c["date"]).is_some())
        {
            let evidence = Line {
                text: format!("Ngày phát hiện: {}", line.text),
                ..line.clone()
            };
            add(fields, ViolationStart, &candidate["date"], &evidence, true);
        }
    }
}

// A quoted offence followed by "cụ thể" ends before the narrative, which
// may run over several pages and include unrelated dates and citations.
fn quoted_behavior(text: &str) -> Option<String> {
    let rest = text.strip_prefix(['“', '"'])?;
    let (quote, suffix) = rest.split_once(['”', '"'])?;
    if quote.trim().is_empty()
        || !lookup_key(suffix.trim_start_matches([';', ',', '.', ' '])).starts_with("cu the:")
    {
        return None;
    }
    Some(quote.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn check_organization_name(doc: &mut DetectedDocument, lines: &[Line]) {
    // Uppercase OCR often confuses Vietnamese tone marks. Only use the
    // explicitly quoted new name when all base letters match the party.
    static RENAMED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"doi ten thanh\s*["“]([^"”]{5,200})["”]"#).unwrap());
    let [party] = doc.parties.as_mut_slice() else {
        return;
    };
    let Some(name) = party.iter_mut().find(|c| c.key == OrganizationName) else {
        return;
    };
    let key = lookup_key(&name.value);
    for pair in lines.windows(2) {
        if !pair[0].ocr
            || pair[0].page != pair[1].page
            || !lookup_key(&pair[0].text).contains("doi ten thanh")
        {
            continue;
        }
        let text = format!("{} {}", pair[0].text, pair[1].text);
        let folded = Folded::new(&text);
        if let Some(found) = RENAMED.captures(&folded.value).and_then(|c| c.get(1))
            && lookup_key(found.as_str()) == key
        {
            let quoted = &text[folded.offsets[found.start()]..folded.offsets[found.end()]];
            if quoted.to_uppercase() != name.value.to_uppercase() {
                name.value = quoted.to_uppercase();
                name.uncertain = true;
                name.source
                    .push_str(&format!(" · {} · {quoted}", pair[0].source));
            }
            break;
        }
    }
}

fn collect_deputy_signature(lines: &[Line], fields: &mut Vec<Candidate>) {
    static RANK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(?:thieu|trung|thuong|dai) (?:ta|uy|tuong) (\p{L}+(?: \p{L}+){1,5})$")
            .unwrap()
    });
    for (index, line) in lines.iter().enumerate() {
        let title = Folded::new(&line.text);
        let Some(start) = title.value.find("pho truong cong an ") else {
            continue;
        };
        if index == 0
            || lines[index - 1].page != line.page
            || !lookup_key(&lines[index - 1].text).contains("kt. truong cong an ")
        {
            continue;
        }
        for next in lines[index + 1..]
            .iter()
            .take(4)
            .take_while(|n| n.page == line.page)
        {
            let folded = Folded::new(&next.text);
            if let Some(name) = RANK.captures(&folded.value).and_then(|c| c.get(1)) {
                add(
                    fields,
                    SignerTitle,
                    &line.text[title.offsets[start]..],
                    line,
                    true,
                );
                add(
                    fields,
                    Signer,
                    &next.text[folded.offsets[name.start()]..],
                    next,
                    true,
                );
                return;
            }
        }
    }
}

fn collect(lines: &[Line], heading_index: usize, kind: Kind) -> DetectedDocument {
    let minutes = kind == Kind::ViolationMinutes;
    let mut doc = DetectedDocument {
        kind,
        location: String::new(),
        parties: Vec::new(),
        case_fields: Vec::new(),
    };
    let mut party = Vec::new();
    let mut role = Other;
    let mut continuation = None;
    let mut behavior: Option<BehaviorText<'_>> = None;
    let mut main_fine_at = None;
    let mut after_main_sanction = false;
    for (index, line) in lines.iter().enumerate() {
        let original: String = line.text.nfc().collect();
        let folded = Folded::new(&original);
        let lowercase = folded.value.trim();
        let decision_party = !minutes
            && role == Other
            && index > heading_index
            && ((NUMBERED_SECTION.is_match(lowercase)
                && lowercase.contains("doi voi")
                && lowercase.contains("co ten")
                && lowercase.contains("sau day"))
                || (lowercase.starts_with("doi voi")
                    && index > 0
                    && lookup_key(&lines[index - 1].text).contains("xu phat vi pham")));
        let next_role = if decision_party {
            Party
        } else {
            transition(lowercase, role)
        };
        if role == Party && next_role != Party && !party.is_empty() {
            doc.parties.push(std::mem::take(&mut party));
        }
        role = next_role;
        if lowercase.starts_with("ghi chu:")
            || lowercase.starts_with("huong dan ghi")
            || lowercase.starts_with("(1) ghi")
            || lowercase.starts_with("(1) viet")
        {
            if let Some(block) = behavior.take() {
                block.finish(&mut doc.case_fields);
            }
            break;
        }
        if minutes
            && (lowercase.starts_with("hom nay")
                || index <= heading_index + 8
                    && lowercase.contains("ngay")
                    && lowercase.contains(" tru so"))
        {
            if let Some((_, location)) = lowercase.split_once(" tai ") {
                let offset = folded.value.len() - location.len();
                add(
                    &mut doc.case_fields,
                    MinutesLocation,
                    &original[folded.offsets[offset]..],
                    line,
                    true,
                );
            }
        }
        if !minutes && lowercase.starts_with("can cu ") && lowercase.contains("nghi dinh") {
            static DECREE: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"nghi dinh (?:so )?\d+/\d{4}/nd-cp\b").unwrap());
            let citation = DECREE.find(&folded.value).map_or(original.as_str(), |m| {
                &original[folded.offsets[m.start()]..folded.offsets[m.end()]]
            });
            add(&mut doc.case_fields, LegalDocument, citation, line, true);
        }

        if !minutes && role == Facts {
            if OTHER_SANCTION.is_match(lowercase) {
                after_main_sanction = true;
                main_fine_at = None;
            }
            if !after_main_sanction && FINE_LABEL.is_match(lowercase) {
                main_fine_at = Some(index);
                add(
                    &mut doc.case_fields,
                    Sanction,
                    SanctionKind::Fine.label(),
                    line,
                    false,
                );
            }
            if let Some(start) = main_fine_at
                && index <= start + 3
            {
                let amount = STATED_AMOUNT.captures(lowercase).or_else(|| {
                    (index == start
                        || AMOUNT_CONTINUATION.is_match(lowercase)
                        || ["bang so", "so tien", "phat tien", "tien phat"]
                            .iter()
                            .any(|label| lowercase.contains(label)))
                    .then(|| FINE_AMOUNT.captures(&original))
                    .flatten()
                });
                if let Some(amount) = amount {
                    add(&mut doc.case_fields, Fine, &amount[1], line, index != start);
                    main_fine_at = None;
                }
            }
        }

        let matches: Vec<_> = ANCHORS.captures_iter(&folded.value).collect();
        if role == Party
            && line.ocr
            && !party
                .iter()
                .any(|field: &Candidate| matches!(field.key, PersonName | OrganizationName))
            && !matches.iter().any(|capture| {
                COMPILED_LABELS
                    .matches(&lookup_key(&capture["label"]))
                    .into_iter()
                    .any(|i| matches!(LABELS[i].key, PersonName | OrganizationName))
            })
            && let Some(first) = matches
                .first()
                .filter(|capture| &capture["label"] == "gioi tinh")
        {
            let prefix = &original[..folded.offsets[first.get(0).unwrap().start()]];
            if let Some((_, name)) = prefix.rsplit_once([':', '：']) {
                let name = name
                    .trim_matches(|ch: char| ch.is_whitespace() || [';', ',', '.'].contains(&ch));
                if name.split_whitespace().count() >= 2
                    && name
                        .chars()
                        .all(|ch| ch.is_alphabetic() || ch.is_whitespace() || ch == '-')
                {
                    add(&mut party, PersonName, name, line, true);
                }
            }
        }
        if let Some(mut block) = behavior.take() {
            if matches.is_empty()
                && role == Facts
                && !after_main_sanction
                && main_fine_at.is_none()
                && !NUMBERED_SECTION.is_match(lowercase)
                && !lowercase.ends_with(':')
                && !lowercase.starts_with("can cu")
                && !lowercase.starts_with("quy dinh tai")
                && block.lines < 8
                && block.value.len() + original.len() < 2_000
            {
                if !block.value.is_empty() {
                    block.value.push('\n');
                }
                block.value.push_str(&original);
                block.lines += 1;
                block.last = line;
                behavior = Some(block);
            } else {
                block.finish(&mut doc.case_fields);
            }
        }
        if matches.is_empty() {
            if let Some(key) = continuation.take() {
                let numbered = NUMBERED_SECTION.is_match(lowercase);
                if !numbered && role == Party && lowercase.split_whitespace().count() >= 2 {
                    add(&mut party, key, &original, line, true);
                }
            }
            continue;
        }
        continuation = None;
        for (i, capture) in matches.iter().enumerate() {
            let whole = capture.get(0).unwrap();
            let label = lookup_key(&capture["label"]);
            let Some(spec) = COMPILED_LABELS
                .matches(&label)
                .into_iter()
                .map(|i| LABELS[i])
                .find(|spec| spec.role.is_none_or(|limit| limit == role))
            else {
                continue;
            };
            let end = matches
                .get(i + 1)
                .map_or(folded.value.len(), |m| m.get(0).unwrap().start());
            let value = &original[folded.offsets[whole.end()]..folded.offsets[end]];
            let key = spec.key;
            if minutes
                && matches!(
                    key,
                    Signer | SignerTitle | LegalDocument | Provision | Sanction | Fine
                )
                || !minutes && matches!(key, MinutesLocation | Key::Maker)
            {
                continue;
            }
            if role == Party && spec.role == Some(Party) {
                if matches!(key, Gender | IdentityIssuedOn | IdentityIssuer)
                    && party.iter().any(|field| {
                        matches!(
                            field.key,
                            OrganizationName | EnterpriseNumber | RegistrationNumber | Headquarters
                        )
                    })
                {
                    continue;
                }
                if matches!(key, PersonName | OrganizationName)
                    && party
                        .iter()
                        .any(|c: &Candidate| matches!(c.key, PersonName | OrganizationName))
                {
                    doc.parties.push(std::mem::take(&mut party));
                }
                if value.trim().is_empty() {
                    continuation = Some(key);
                } else {
                    add(&mut party, key, value, line, false);
                }
            } else if key == Sanction
                && !after_main_sanction
                && (lookup_key(value).contains("phat tien")
                    || (value
                        .trim_matches(|ch: char| !ch.is_alphanumeric())
                        .is_empty()
                        && matches
                            .get(i + 1)
                            .is_some_and(|next| &next["label"] == "phat tien")))
            {
                main_fine_at = Some(index);
                add(
                    &mut doc.case_fields,
                    Sanction,
                    SanctionKind::Fine.label(),
                    line,
                    false,
                );
                if let Some(amount) = FINE_AMOUNT.captures(value) {
                    add(&mut doc.case_fields, Fine, &amount[1], line, false);
                    main_fine_at = None;
                }
            } else if key == Fine {
                if role == Facts && !after_main_sanction {
                    if let Some(amount) = FINE_AMOUNT.captures(value) {
                        add(&mut doc.case_fields, Fine, &amount[1], line, false);
                    } else if fine(value).is_some() {
                        add(&mut doc.case_fields, Fine, value, line, true);
                    }
                }
            } else if key == Behavior {
                if i + 1 == matches.len() {
                    behavior = Some(BehaviorText {
                        first: line,
                        last: line,
                        value: value.trim().to_owned(),
                        lines: 1,
                    });
                } else {
                    collect_violation_facts(value, line, &mut doc.case_fields);
                    add(&mut doc.case_fields, key, value, line, false);
                }
            } else if key == ViolationStart && lookup_key(value).starts_with("tu ") {
                collect_violation_facts(value, line, &mut doc.case_fields);
            } else {
                add(&mut doc.case_fields, key, value, line, false);
            }
        }
    }
    if let Some(block) = behavior {
        block.finish(&mut doc.case_fields);
    }
    if !party.is_empty() {
        doc.parties.push(party);
    }
    collect_discovery_date(lines, &mut doc.case_fields);
    if !minutes {
        check_organization_name(&mut doc, lines);
        collect_deputy_signature(lines, &mut doc.case_fields);
    }
    doc
}

fn add(fields: &mut Vec<Candidate>, key: Key, raw: &str, line: &Line, uncertain: bool) {
    let raw = raw.trim_matches(|c: char| c.is_whitespace() || ":;><+*".contains(c));
    let raw = raw.trim_end_matches(['.', ',', ';', ')']).trim();
    if raw.len() > 4_000
        || raw.is_empty()
        || raw == "/"
        || raw.contains("...")
        || raw.contains('…')
        || raw.starts_with(['<', '{', '['])
        || !raw.chars().any(char::is_alphanumeric)
    {
        return;
    }
    let value = match key {
        PersonName => {
            let folded = Folded::new(raw);
            ["ong ", "ba "]
                .iter()
                .find(|prefix| folded.value.starts_with(**prefix))
                .map_or(raw, |prefix| &raw[folded.offsets[prefix.len()]..])
                .trim()
                .to_owned()
        }
        Gender => match lookup_key(raw).as_str() {
            "nam" => "Nam".into(),
            "nu" => "Nữ".into(),
            _ => raw.into(),
        },
        Identity => raw
            .split(|c: char| !c.is_ascii_digit())
            .find(|part| part.len() == 12)
            .unwrap_or(raw)
            .into(),
        BirthDate | IdentityIssuedOn | ViolationStart | ViolationEnd => date(raw)
            .map(|date| date.format("%d/%m/%Y").to_string())
            .unwrap_or_else(|| raw.into()),
        Fine => fine(raw)
            .map(|value| value.to_string())
            .unwrap_or_else(|| raw.into()),
        _ => raw.into(),
    };
    if fields
        .iter()
        .any(|field| field.key == key && field.value == value)
    {
        return;
    }
    let duplicate = fields
        .iter_mut()
        .filter(|field| field.key == key)
        .fold(false, |_, field| {
            field.uncertain = true;
            true
        });
    let suspect = uncertain
        || duplicate
        || !key.valid(&value)
        || line.ocr
            && matches!(
                key,
                Identity
                    | EnterpriseNumber
                    | RegistrationNumber
                    | BirthDate
                    | IdentityIssuedOn
                    | Fine
                    | ViolationStart
                    | ViolationEnd
            );
    fields.push(Candidate {
        key,
        value,
        uncertain: suspect,
        source: format!(
            "{} · {}",
            line.source,
            line.text.chars().take(320).collect::<String>()
        ),
    });
}
