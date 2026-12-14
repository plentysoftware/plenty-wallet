//! Apple Wallet passes (.pkpass), read fresh from Apple's published pass format (handover §8): a .pkpass is a zip
//! with `pass.json`, its pictures, and translations in `xx.lproj/pass.strings`. The facts are 0.20.4's: which
//! translation, colours as `rgb()`, `rgba()` or hex, ISO 8601 dates, the title, Where, a bundle's passes, the
//! limits, and the updates from whoever issued the pass (https only, redirects too, the same pass only).

use serde_json::{Map, Value};

use crate::barcode;
use crate::format::{self, Region};
use crate::json::{content, take_utf16};
use crate::record::{self, Card, NO_BARCODE};
use crate::zipfile::{self, ZipProblem};

/// One field of a pass (a gate, a seat, a time).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// Its key in pass.json.
    pub key: String,
    /// Its label, translated.
    pub label: String,
    /// Its value as people read it (dates, times and money in the phone's style).
    pub value: String,
}

/// A pass, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pass {
    /// `boardingPass`, `eventTicket`, `coupon`, `storeCard` or `generic`.
    pub style: String,
    /// `organizationName`, translated.
    pub organisation: String,
    /// `description`, translated.
    pub description: String,
    /// `logoText`, translated.
    pub logo_text: String,
    /// `serialNumber`.
    pub serial: String,
    /// `passTypeIdentifier`.
    pub type_id: String,
    /// What its barcode holds.
    pub message: String,
    /// Its barcode's format, by ZXing's name.
    pub format: String,
    /// The words under its barcode, translated.
    pub alt_text: String,
    /// `backgroundColor`.
    pub background: Option<i32>,
    /// `foregroundColor`.
    pub foreground: Option<i32>,
    /// `labelColor`.
    pub label: Option<i32>,
    /// `relevantDate`, or the first of `relevantDates` (ms).
    pub relevant: Option<i64>,
    /// `expirationDate` (ms).
    pub expires: Option<i64>,
    /// Cancelled by whoever issued it.
    pub voided: bool,
    /// `webServiceURL`, without a trailing slash.
    pub web_service: String,
    /// `authenticationToken`.
    pub auth_token: String,
    /// The transit type without its `PKTransitType` ("Air", "Train"...).
    pub transit: String,
    /// The header fields.
    pub header: Vec<Field>,
    /// The primary fields.
    pub primary: Vec<Field>,
    /// The secondary fields.
    pub secondary: Vec<Field>,
    /// The auxiliary fields.
    pub auxiliary: Vec<Field>,
    /// The fields on the back.
    pub back: Vec<Field>,
    /// The best picture of each kind (`logo`, `icon`, `strip`, `thumbnail`, `background`, `footer`).
    pub images: Vec<(String, Vec<u8>)>,
    /// Each location's `relevantText`, translated.
    pub locations: Vec<String>,
}

/// Why a file isn't a pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotAPass {
    /// Not a zip, or broken.
    NotZip,
    /// More than the limit unpacked, or too many files.
    TooBig,
    /// No pass.json.
    NoPassJson,
    /// pass.json can't be read.
    Unreadable,
}

impl From<ZipProblem> for NotAPass {
    fn from(p: ZipProblem) -> Self {
        match p {
            ZipProblem::TooBig | ZipProblem::TooMany => NotAPass::TooBig,
            _ => NotAPass::NotZip,
        }
    }
}

impl Pass {
    /// What to call it (0.20.4's): a flight's airline and route, an event's name, or the shop; at most 80.
    pub fn title(&self) -> String {
        let first =
            |fields: &[Field], i: usize| fields.get(i).map(|f| f.value.clone()).unwrap_or_default();
        let t = match self.style.as_str() {
            "boardingPass" => {
                let from = first(&self.primary, 0);
                let to = first(&self.primary, 1);
                let who = if self.logo_text.is_empty() {
                    self.organisation.clone()
                } else {
                    self.logo_text.clone()
                };
                if !from.is_empty() && !to.is_empty() {
                    format!("{who} {from} → {to}").trim().to_string()
                } else if self.description.is_empty() {
                    who
                } else {
                    self.description.clone()
                }
            }
            "eventTicket" => match self
                .primary
                .first()
                .map(|f| f.value.clone())
                .filter(|v| !v.trim().is_empty())
            {
                Some(v) => v,
                None if self.description.is_empty() => self.organisation.clone(),
                None => self.description.clone(),
            },
            _ => [&self.logo_text, &self.organisation, &self.description]
                .into_iter()
                .find(|s| !s.is_empty())
                .cloned()
                .unwrap_or_default(),
        };
        take_utf16(&t, 80)
    }

    /// A ticket or boarding pass (a store card or coupon acts like a card).
    pub fn is_ticket(&self) -> bool {
        self.style == "boardingPass" || self.style == "eventTicket"
    }

    /// It can be updated by whoever issued it: an https address that isn't on this phone or its network, a
    /// token, a type and a serial number.
    pub fn can_update(&self) -> bool {
        self.web_service.starts_with("https://")
            && !host_is_local(&self.web_service)
            && !self.auth_token.is_empty()
            && !self.type_id.is_empty()
            && !self.serial.is_empty()
    }

    /// A flight: a boarding pass whose transit type is Air or not given (its reminder comes earlier).
    pub fn is_flight(&self) -> bool {
        self.style == "boardingPass"
            && (self.transit.is_empty() || self.transit.eq_ignore_ascii_case("air"))
    }

    /// Every field on the front, in order.
    pub fn all_fields(&self) -> Vec<&Field> {
        self.header
            .iter()
            .chain(&self.primary)
            .chain(&self.secondary)
            .chain(&self.auxiliary)
            .collect()
    }

    /// A picture by kind.
    pub fn image(&self, kind: &str) -> Option<&[u8]> {
        self.images
            .iter()
            .find(|(k, _)| k == kind)
            .map(|(_, d)| d.as_slice())
    }

    /// The pass's own logo for its card face and badge (handover §6.1): `logo` (the sharpest there is), else
    /// `icon`.
    pub fn logo(&self) -> Option<&[u8]> {
        self.image("logo").or_else(|| self.image("icon"))
    }

    /// The card made from it (0.20.4's `toItem`; the .pkpass itself is kept as `pass_file`): a ticket is a pass in
    /// "Tickets", a store card or coupon is a card.
    pub fn to_card(&self, pass_file: &str, now: i64) -> Card {
        let fields = self.all_fields();
        let where_ = fields
            .iter()
            .find(|f| {
                let k = f.key.to_lowercase();
                k.contains("venue") || k.contains("location") || k.contains("gate")
            })
            .map(|f| f.value.clone())
            .or_else(|| self.locations.first().cloned())
            .unwrap_or_default();
        let mut c = Card::new(
            &Some(self.title())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "Pass".into()),
            now,
        );
        c.kind = if self.is_ticket() {
            record::PASS
        } else {
            record::CARD
        }
        .into();
        c.number = self.message.clone();
        c.format = if self.message.is_empty() {
            NO_BARCODE.into()
        } else {
            self.format.clone()
        };
        c.shown = self.alt_text.clone();
        c.colour = self.background.unwrap_or(record::DEFAULT_COLOUR);
        c.when_at = self.relevant;
        c.expiry = self.expires;
        c.where_ = take_utf16(&where_, 120);
        c.pass = pass_file.into();
        c.group = if self.is_ticket() {
            "Tickets".into()
        } else {
            String::new()
        };
        c
    }
}

/// Text in UTF-8 or UTF-16 (pass.strings files are often UTF-16 with a byte-order mark).
pub fn text(b: &[u8]) -> String {
    fn utf16(b: &[u8], le: bool) -> String {
        let units: Vec<u16> = b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| {
                if le {
                    u16::from_le_bytes(*p)
                } else {
                    u16::from_be_bytes(*p)
                }
            })
            .collect();
        String::from_utf16_lossy(&units)
    }
    match b {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).to_string(),
        _ => String::from_utf8_lossy(b).to_string(),
    }
}

/// "rgb(22, 54, 92)", "rgba(…)" or "#16365C".
pub fn colour(s: &str) -> Option<i32> {
    let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if t.is_empty() {
        return None;
    }
    if let Some(p) = t.find("rgb") {
        let rest = t.get(p + 3..)?;
        let rest = rest.strip_prefix('a').unwrap_or(rest);
        if let Some(inner) = rest.strip_prefix('(').and_then(|r| r.split(')').next()) {
            let parts: Vec<&str> = inner.split(',').collect();
            let ok_alpha = parts
                .get(3)
                .is_none_or(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_digit() || c == '.'));
            if (parts.len() == 3 || parts.len() == 4) && ok_alpha {
                let n = |i: usize| -> Option<i32> {
                    let v = parts.get(i)?;
                    if v.is_empty() || !v.chars().all(|c| c.is_ascii_digit()) {
                        return None;
                    }
                    Some(v.parse::<i64>().unwrap_or(255).clamp(0, 255) as i32)
                };
                if let (Some(r), Some(g), Some(b)) = (n(0), n(1), n(2)) {
                    return Some(((0xFF_i64 << 24) as i32) | (r << 16) | (g << 8) | b);
                }
            }
        }
    }
    record::parse_colour(&t)
}

/// An ISO 8601 date with its zone ("2026-12-05T07:05+10:00", "…Z", seconds or the zone's colon left out), as ms.
pub fn date(s: &str) -> Option<i64> {
    if s.trim().is_empty() {
        return None;
    }
    s.trim()
        .parse::<jiff::Timestamp>()
        .ok()
        .map(|t| t.as_millisecond())
}

/// pass.json's text made readable: a byte-order mark gone, and commas before `}` or `]` dropped (passes from
/// some issuers have them; 0.20.4 read leniently).
fn tidy_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_str = false;
    let mut escaped = false;
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if in_str {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        if c == '"' {
            in_str = true;
        }
        if c == ',' {
            let next = chars.iter().skip(i + 1).find(|c| !c.is_whitespace());
            if matches!(next, Some('}') | Some(']')) {
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn unescape(s: &str) -> String {
    s.replace("\\n", "\n")
        .replace("\\\"", "\"")
        .replace("\\\\", "\\")
}

/// The `"key" = "value";` lines of a pass.strings.
pub fn read_strings(text: &str) -> Vec<(String, String)> {
    fn quoted(chars: &[char], mut i: usize) -> Option<(String, usize)> {
        if chars.get(i) != Some(&'"') {
            return None;
        }
        i += 1;
        let mut s = String::new();
        loop {
            match chars.get(i)? {
                '\\' => {
                    s.push('\\');
                    s.push(*chars.get(i + 1)?);
                    i += 2;
                }
                '"' => return Some((s, i + 1)),
                c => {
                    s.push(*c);
                    i += 1;
                }
            }
        }
    }
    let chars: Vec<char> = text.chars().collect();
    let skip_ws = |mut i: usize| {
        while chars.get(i).is_some_and(|c| c.is_whitespace()) {
            i += 1;
        }
        i
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if let Some((k, after_k)) = quoted(&chars, i) {
            let j = skip_ws(after_k);
            if chars.get(j) == Some(&'=') {
                let j = skip_ws(j + 1);
                if let Some((v, after_v)) = quoted(&chars, j) {
                    let e = skip_ws(after_v);
                    if chars.get(e) == Some(&';') {
                        out.push((unescape(&k), unescape(&v)));
                        i = e + 1;
                        continue;
                    }
                }
            }
            i = after_k;
            continue;
        }
        i += 1;
    }
    out
}

/// The translations for `language` (else English, else the first), from `xx.lproj/pass.strings`.
fn strings(files: &[(String, Vec<u8>)], language: &str) -> Vec<(String, String)> {
    let all: Vec<&(String, Vec<u8>)> = files
        .iter()
        .filter(|(n, _)| n.ends_with(".lproj/pass.strings"))
        .collect();
    let pick = all
        .iter()
        .find(|(n, _)| n.starts_with(&format!("{language}.lproj")))
        .or_else(|| all.iter().find(|(n, _)| n.starts_with("en.lproj")))
        .or_else(|| all.first());
    pick.map(|(_, d)| read_strings(&text(d)))
        .unwrap_or_default()
}

/// The picture a file name is, if it's one: (language, kind, "@2x"/"@3x"/"").
fn image_name(name: &str) -> Option<(String, String, String)> {
    let (lang, rest) = match name.split_once(".lproj/") {
        Some((l, r))
            if !l.is_empty()
                && l.chars()
                    .all(|c| c.is_ascii_alphabetic() || c == '_' || c == '-') =>
        {
            (l.to_string(), r)
        }
        Some(_) => return None,
        None => (String::new(), name),
    };
    let stem = rest.strip_suffix(".png")?;
    let (kind, size) = match stem.rsplit_once('@') {
        Some((k, s @ ("2x" | "3x"))) => (k, format!("@{s}")),
        Some(_) => return None,
        None => (stem, String::new()),
    };
    matches!(
        kind,
        "logo" | "icon" | "strip" | "thumbnail" | "background" | "footer"
    )
    .then(|| (lang, kind.to_string(), size))
}

fn date_style(s: Option<&str>) -> Option<&'static str> {
    match s? {
        "PKDateStyleShort" => Some("d/M/yy"),
        "PKDateStyleMedium" => Some("d MMM yyyy"),
        "PKDateStyleLong" | "PKDateStyleFull" => Some("d MMMM yyyy"),
        _ => None,
    }
}

/// A field's value as people read it: dates and times in the phone's style, money with its currency.
fn field_value(
    raw: &str,
    f: &Map<String, Value>,
    tr: &dyn Fn(&str) -> String,
    r: &Region,
) -> String {
    let style = |k: &str| f.get(k).and_then(content);
    let ds = style("dateStyle");
    let ts = style("timeStyle");
    if ds.is_some() || ts.is_some() {
        if let Ok(t) = raw.parse::<jiff::Timestamp>() {
            let ignore = style("ignoresTimeZone").as_deref() == Some("true");
            let dt = if ignore {
                raw.parse::<jiff::civil::DateTime>()
                    .unwrap_or_else(|_| t.to_zoned(jiff::tz::TimeZone::UTC).datetime())
            } else {
                t.to_zoned(r.tz.clone()).datetime()
            };
            let d = date_style(ds.as_deref());
            let tm = date_style(ts.as_deref());
            let time = || {
                let fake = dt
                    .to_zoned(jiff::tz::TimeZone::UTC)
                    .map(|z| z.timestamp().as_millisecond())
                    .unwrap_or(0);
                format::time(
                    fake,
                    &Region {
                        tz: jiff::tz::TimeZone::UTC,
                        ..r.clone()
                    },
                )
            };
            match (d, tm) {
                (Some(p), Some(_)) => {
                    return format!("{}, {}", format::date_in(dt.date(), p), time())
                }
                (Some(p), None) => return format::date_in(dt.date(), p),
                (None, Some(_)) => return time(),
                (None, None) => return raw.to_string(),
            }
        }
    }
    if let Some(code) = style("currencyCode") {
        if let Some(v) = crate::balance::Dec::parse(raw.trim()) {
            return if crate::balance::is_currency(&code) {
                format::money(v, &code, r)
            } else {
                format!("{raw} {code}")
            };
        }
    }
    tr(raw)
}

/// A pass from its files (a .pkpass unzipped, or a folder from PassAndroid's export), translated for
/// `language`.
pub fn parse_files(
    files: &[(String, Vec<u8>)],
    language: &str,
    r: &Region,
) -> Result<Pass, NotAPass> {
    let pass_json = zipfile::get(files, "pass.json").ok_or(NotAPass::NoPassJson)?;
    let root: Value =
        serde_json::from_str(&tidy_json(&text(pass_json))).map_err(|_| NotAPass::Unreadable)?;
    let root = root.as_object().ok_or(NotAPass::Unreadable)?;
    let strings = strings(files, language);
    let tr = |s: &str| -> String {
        strings
            .iter()
            .find(|(k, _)| k == s)
            .map(|(_, v)| v.clone())
            .unwrap_or_else(|| s.to_string())
    };
    let str_in = |o: Option<&Map<String, Value>>, k: &str| -> String {
        o.and_then(|o| o.get(k))
            .and_then(content)
            .unwrap_or_default()
    };
    let style = [
        "boardingPass",
        "eventTicket",
        "coupon",
        "storeCard",
        "generic",
    ]
    .into_iter()
    .find(|s| root.get(*s).is_some_and(Value::is_object))
    .unwrap_or("generic");
    let body = root.get(style).and_then(Value::as_object);
    let fields = |name: &str| -> Vec<Field> {
        body.and_then(|b| b.get(name))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|e| {
                        let f = e.as_object()?;
                        let raw = f.get("value").and_then(content).unwrap_or_default();
                        f.get("value")?;
                        let shown = field_value(&raw, f, &tr, r);
                        if shown.trim().is_empty() {
                            return None;
                        }
                        Some(Field {
                            key: str_in(Some(f), "key"),
                            label: tr(&str_in(Some(f), "label")),
                            value: shown,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let barcode = root
        .get("barcodes")
        .and_then(Value::as_array)
        .and_then(|a| {
            a.iter()
                .find(|b| barcode::normalise(&str_in(b.as_object(), "format")) != NO_BARCODE)
        })
        .and_then(Value::as_object)
        .or_else(|| root.get("barcode").and_then(Value::as_object));
    // the best picture of each kind: this language's (or no language's) first, then any, the sharpest first
    let mut found: Vec<(bool, String, String, &Vec<u8>)> = files
        .iter()
        .filter_map(|(name, data)| {
            let (lang, kind, size) = image_name(name)?;
            Some((lang.is_empty() || lang == language, size, kind, data))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    let mut images: Vec<(String, Vec<u8>)> = Vec::new();
    for (_, _, kind, data) in found {
        if !images.iter().any(|(k, _)| *k == kind) {
            images.push((kind, data.clone()));
        }
    }
    let relevant = date(&str_in(Some(root), "relevantDate")).or_else(|| {
        let first = root.get("relevantDates")?.as_array()?.first()?.as_object();
        date(&str_in(first, "startDate")).or_else(|| date(&str_in(first, "date")))
    });
    Ok(Pass {
        style: style.into(),
        organisation: tr(&str_in(Some(root), "organizationName")),
        description: tr(&str_in(Some(root), "description")),
        logo_text: tr(&str_in(Some(root), "logoText")),
        serial: str_in(Some(root), "serialNumber"),
        type_id: str_in(Some(root), "passTypeIdentifier"),
        message: str_in(barcode, "message"),
        format: barcode::normalise(&str_in(barcode, "format")),
        alt_text: tr(&str_in(barcode, "altText")),
        background: colour(&str_in(Some(root), "backgroundColor")),
        foreground: colour(&str_in(Some(root), "foregroundColor")),
        label: colour(&str_in(Some(root), "labelColor")),
        relevant,
        expires: date(&str_in(Some(root), "expirationDate")),
        voided: str_in(Some(root), "voided") == "true",
        web_service: str_in(Some(root), "webServiceURL")
            .trim_end_matches('/')
            .to_string(),
        auth_token: str_in(Some(root), "authenticationToken"),
        transit: {
            let t = str_in(body, "transitType");
            t.strip_prefix("PKTransitType")
                .map(str::to_string)
                .unwrap_or(t)
        },
        header: fields("headerFields"),
        primary: fields("primaryFields"),
        secondary: fields("secondaryFields"),
        auxiliary: fields("auxiliaryFields"),
        back: fields("backFields"),
        images,
        locations: root
            .get("locations")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|l| tr(&str_in(l.as_object(), "relevantText")))
                    .filter(|t| !t.trim().is_empty())
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// A .pkpass's bytes, read (up to 30 MB unzipped).
pub fn parse(bytes: &[u8], language: &str, r: &Region) -> Result<Pass, NotAPass> {
    let files = zipfile::unzip(bytes, zipfile::PASS_LIMIT, None)?;
    parse_files(&files, language, r)
}

/// Every pass in a .pkpasses bundle (a zip of .pkpass files) or a PassAndroid export (a zip of pass folders), up
/// to 200 MB unzipped; a .pkpass on its own is itself.
pub fn split_bundle(bytes: &[u8]) -> Result<Vec<Vec<u8>>, NotAPass> {
    let files = zipfile::unzip(bytes, zipfile::BUNDLE_LIMIT, None)?;
    if zipfile::get(&files, "pass.json").is_some() {
        return Ok(vec![bytes.to_vec()]);
    }
    let mut out: Vec<Vec<u8>> = files
        .iter()
        .filter(|(n, _)| n.to_lowercase().ends_with(".pkpass"))
        .map(|(_, d)| d.clone())
        .collect();
    for (name, _) in files.iter().filter(|(n, _)| n.ends_with("/pass.json")) {
        let dir = name.strip_suffix("pass.json").unwrap_or_default();
        let inside: Vec<(String, Vec<u8>)> = files
            .iter()
            .filter_map(|(n, d)| Some((n.strip_prefix(dir)?.to_string(), d.clone())))
            .collect();
        if let Some(z) = zipfile::zip(&inside, None) {
            out.push(z);
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- updates from whoever issued the pass

/// The most a pass update reads, whatever the server sends (20 MB).
pub const MAX_UPDATE_BYTES: u64 = 20 * 1024 * 1024;
/// How many redirects are followed.
pub const MAX_REDIRECTS: usize = 3;
/// How long to wait to connect, then to read (ms).
pub const TIMEOUTS_MS: (u64, u64) = (15_000, 20_000);

/// Java's `URLEncoder.encode(s, "UTF-8")` with "+" as "%20".
fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'*' | b'_') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The address's host, lower case.
fn host(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let hostport = authority
        .rsplit_once('@')
        .map(|(_, h)| h)
        .unwrap_or(authority);
    let host = if let Some(v6) = hostport.strip_prefix('[') {
        v6.split(']').next()?.to_string()
    } else {
        hostport.split(':').next()?.to_string()
    };
    Some(host.to_lowercase())
}

/// An address on this phone or its own network (never asked, handover §8).
pub fn host_is_local(url: &str) -> bool {
    let Some(h) = host(url) else { return true };
    if h.is_empty()
        || h == "localhost"
        || h.ends_with(".localhost")
        || h.ends_with(".local")
        || !h.contains(['.', ':'])
    {
        return true;
    }
    if let Ok(ip) = h.parse::<std::net::IpAddr>() {
        return match ip {
            std::net::IpAddr::V4(v4) => {
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    || v4.is_unspecified()
                    || v4.is_broadcast()
            }
            std::net::IpAddr::V6(v6) => {
                v6.is_loopback()
                    || v6.is_unspecified()
                    || (v6
                        .segments()
                        .first()
                        .is_some_and(|s| (s & 0xfe00) == 0xfc00 || (s & 0xffc0) == 0xfe80))
            }
        };
    }
    false
}

/// What to ask (Apple's web service for passes): `GET <webServiceURL>/v1/passes/<type>/<serial>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRequest {
    /// The address.
    pub url: String,
    /// `Authorization: ApplePass <token>`, and `If-Modified-Since` when the pass file's time is known.
    pub headers: Vec<(String, String)>,
}

/// The request for a newer copy of `p`, if it can be updated. `kept_at`: when the pass file was saved (ms).
pub fn update_request(p: &Pass, kept_at: Option<i64>) -> Option<UpdateRequest> {
    if !p.can_update() {
        return None;
    }
    let url = format!(
        "{}/v1/passes/{}/{}",
        p.web_service,
        url_encode(&p.type_id),
        url_encode(&p.serial)
    );
    let mut headers = vec![(
        "Authorization".to_string(),
        format!("ApplePass {}", p.auth_token),
    )];
    if let Some(t) = kept_at.and_then(|ms| jiff::Timestamp::from_millisecond(ms).ok()) {
        headers.push((
            "If-Modified-Since".to_string(),
            t.to_zoned(jiff::tz::TimeZone::UTC)
                .strftime("%a, %d %b %Y %H:%M:%S GMT")
                .to_string(),
        ));
    }
    Some(UpdateRequest { url, headers })
}

/// Where a redirect from `from` to `location` goes, only ever over https and never to this phone or its network;
/// nothing when it can't be followed.
pub fn redirect(from: &str, location: &str) -> Option<String> {
    let loc = location.trim();
    let to = if loc.contains("://") {
        loc.to_string()
    } else if let Some(rest) = loc.strip_prefix("//") {
        format!("https://{rest}")
    } else {
        let (scheme, rest) = from.split_once("://")?;
        let authority = rest.split(['/', '?', '#']).next()?;
        if loc.starts_with('/') {
            format!("{scheme}://{authority}{loc}")
        } else {
            let path = rest.get(authority.len()..).unwrap_or("");
            let path = path.split(['?', '#']).next().unwrap_or("");
            let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
            format!("{scheme}://{authority}{dir}/{loc}")
        }
    };
    let scheme_ok = to
        .get(..8)
        .is_some_and(|s| s.eq_ignore_ascii_case("https://"));
    (scheme_ok && !host_is_local(&to)).then_some(to)
}

/// What came of asking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A newer copy of the same pass: its bytes and the pass read.
    Updated(Vec<u8>, Box<Pass>),
    /// Nothing new ("It's up to date").
    Same,
    /// It couldn't be checked, or what came wasn't the same pass.
    Cant,
}

/// Reads the answer: 304 or the same bytes is nothing new; anything but 200 can't; a newer copy must be the same
/// pass (type and serial), never a different one swapped in.
pub fn read_update(
    old: &Pass,
    old_bytes: &[u8],
    status: u16,
    body: &[u8],
    language: &str,
    r: &Region,
) -> Outcome {
    if status == 304 {
        return Outcome::Same;
    }
    if status != 200 || body.len() as u64 > MAX_UPDATE_BYTES {
        return Outcome::Cant;
    }
    if body == old_bytes {
        return Outcome::Same;
    }
    match parse(body, language, r) {
        Ok(p) if p.type_id == old.type_id && p.serial == old.serial => {
            Outcome::Updated(body.to_vec(), Box::new(p))
        }
        _ => Outcome::Cant,
    }
}

/// The card with its pass swapped for the newer one (saved as `new_file`): the barcode, words under it and
/// colour from the new pass; its time, Where and expiry when the new one gives them.
pub fn apply_update(c: &Card, fresh: &Pass, new_file: &str, now: i64) -> Card {
    let made = fresh.to_card(new_file, now);
    let mut out = c.clone();
    out.pass = new_file.into();
    out.pass_hash = String::new();
    out.number = made.number;
    out.format = made.format;
    out.shown = made.shown;
    out.when_at = made.when_at.or(c.when_at);
    if !made.where_.is_empty() {
        out.where_ = made.where_;
    }
    out.expiry = made.expiry.or(c.expiry);
    out.colour = made.colour;
    out
}

/// "Pass updates" (`pass_updates`): whether to check in the background now.
pub fn updates_allowed(mode: &str, on_wifi: bool) -> bool {
    match mode {
        "off" => false,
        "wifi" => on_wifi,
        _ => true,
    }
}

/// Whether a card's pass is checked: yours, not archived, with a pass, and not long gone (its time no more than
/// two days ago).
pub fn checked(c: &Card, now: i64) -> bool {
    !c.pass.is_empty()
        && c.is_mine()
        && !c.archived
        && c.when_at.unwrap_or(i64::MAX) >= now - 2 * 86_400_000
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn files(pass: Value, extra: &[(&str, &[u8])]) -> Vec<(String, Vec<u8>)> {
        let mut f = vec![("pass.json".to_string(), serde_json::to_vec(&pass).unwrap())];
        f.extend(extra.iter().map(|(n, d)| (n.to_string(), d.to_vec())));
        f
    }

    fn flight() -> Value {
        json!({
            "formatVersion": 1, "passTypeIdentifier": "pass.au.plentyair", "serialNumber": "PA42-0612",
            "organizationName": "Plenty Air", "description": "Boarding pass", "logoText": "PLENTY AIR",
            "authenticationToken": "secret-token", "webServiceURL": "https://passes.plentyair.example/",
            "relevantDate": "2026-12-14T22:58+10:00", "expirationDate": "2026-12-15T12:00:00Z",
            "backgroundColor": "rgb(22, 54, 92)", "foregroundColor": "#FFFFFF", "labelColor": "rgba(200,200,200,0.5)",
            "barcodes": [{"format": "PKBarcodeFormatMaxi", "message": "x"}, {"format": "PKBarcodeFormatPDF417", "message": "M1SMITH/JOHN", "altText": "seat_label"}],
            "boardingPass": {
                "transitType": "PKTransitTypeAir",
                "headerFields": [{"key": "gate", "label": "gate_label", "value": "4"}],
                "primaryFields": [{"key": "from", "label": "From", "value": "BNE"}, {"key": "to", "label": "To", "value": "MEL"}],
                "auxiliaryFields": [{"key": "boards", "label": "Boards", "value": "2026-12-14T22:28+10:00", "timeStyle": "PKDateStyleShort"},
                                    {"key": "fare", "label": "Fare", "value": 129.5, "currencyCode": "AUD"},
                                    {"key": "blank", "label": "Blank", "value": "  "}],
                "backFields": [{"key": "terms", "label": "Terms", "value": "Be there on time."}]
            },
            "locations": [{"latitude": -27.38, "longitude": 153.11, "relevantText": "Welcome to BNE"}]
        })
    }

    #[test]
    fn a_boarding_pass() {
        let strings =
            "\u{feff}\"gate_label\" = \"Gate\";\n\"seat_label\" = \"Seat 12A \\\"window\\\"\";\n";
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(strings.encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        let f = files(
            flight(),
            &[
                ("fr.lproj/pass.strings", b"\"gate_label\" = \"Porte\";"),
                ("en.lproj/pass.strings", &utf16),
                ("logo.png", b"L1"),
                ("logo@2x.png", b"L2"),
                ("fr.lproj/logo@3x.png", b"LF"),
                ("icon.png", b"I"),
            ],
        );
        let r = Region::default();
        let p = parse_files(&f, "en", &r).unwrap();
        assert_eq!(p.style, "boardingPass");
        assert_eq!(p.title(), "PLENTY AIR BNE → MEL");
        assert_eq!(
            (p.format.as_str(), p.message.as_str()),
            ("PDF_417", "M1SMITH/JOHN")
        );
        assert_eq!(p.alt_text, "Seat 12A \"window\"");
        assert_eq!(p.header[0].label, "Gate");
        assert_eq!(p.background, Some(0xFF16_365C_u32 as i32));
        assert_eq!(p.label, Some(0xFFC8_C8C8_u32 as i32));
        assert_eq!(p.foreground, Some(-1));
        assert_eq!(p.relevant, Some(1_797_253_080_000));
        assert_eq!(p.web_service, "https://passes.plentyair.example");
        assert!(p.can_update() && p.is_flight() && p.is_ticket());
        assert_eq!(p.auxiliary.len(), 2);
        assert_eq!(p.auxiliary[0].value, "10:28 pm");
        assert_eq!(p.auxiliary[1].value, "$129.50");
        assert_eq!(p.back[0].value, "Be there on time.");
        assert_eq!(p.locations, ["Welcome to BNE"]);
        assert_eq!(p.logo(), Some(&b"L2"[..]));
        assert_eq!(parse_files(&f, "fr", &r).unwrap().logo(), Some(&b"LF"[..]));
        assert_eq!(parse_files(&f, "fr", &r).unwrap().header[0].label, "Porte");
        let c = p.to_card("pass-file", 0);
        assert_eq!(
            (
                c.kind.as_str(),
                c.name.as_str(),
                c.group.as_str(),
                c.where_.as_str()
            ),
            ("pass", "PLENTY AIR BNE → MEL", "Tickets", "4")
        );
        assert_eq!(
            (c.when_at, c.expiry, c.shown.as_str()),
            (p.relevant, Some(1_797_336_000_000), "Seat 12A \"window\"")
        );
    }

    #[test]
    fn titles_and_kinds() {
        let r = Region::default();
        let event = json!({"eventTicket": {"primaryFields": [{"key": "event", "value": "Cowboys v Broncos"}]}, "description": "Ticket",
                           "barcode": {"format": "PKBarcodeFormatQR", "message": "T-1"}, "relevantDates": [{"startDate": "2026-12-20T19:35+10:00"}],
                           "voided": true, "locations": [{"relevantText": "Queensland Country Bank Stadium"}]});
        let p = parse_files(&files(event, &[]), "en", &r).unwrap();
        assert_eq!(p.title(), "Cowboys v Broncos");
        assert!(p.voided && !p.can_update() && !p.is_flight());
        assert_eq!(p.format, "QR_CODE");
        let c = p.to_card("", 0);
        assert_eq!(c.where_, "Queensland Country Bank Stadium");
        assert_eq!(c.when_at, Some(1_797_759_300_000));
        let store =
            json!({"storeCard": {}, "organizationName": "FreshMart", "trailing": [1, 2, ], });
        let raw = serde_json::to_string(&store)
            .unwrap()
            .replace("[1,2]", "[1,2,]");
        let p = parse_files(&[("pass.json".into(), raw.into_bytes())], "en", &r).unwrap();
        assert_eq!(p.title(), "FreshMart");
        let c = p.to_card("", 0);
        assert_eq!(
            (c.kind.as_str(), c.format.as_str(), c.group.as_str()),
            ("card", NO_BARCODE, "")
        );
        let p = parse_files(&files(json!({"generic": {}}), &[]), "en", &r).unwrap();
        assert_eq!(p.to_card("", 0).name, "Pass");
        let bus =
            json!({"boardingPass": {"transitType": "PKTransitTypeBus"}, "description": "Bus"});
        let p = parse_files(&files(bus, &[]), "en", &r).unwrap();
        assert!(!p.is_flight());
        assert_eq!(p.title(), "Bus");
    }

    #[test]
    fn broken_files_never_crash() {
        let r = Region::default();
        assert_eq!(parse_files(&[], "en", &r), Err(NotAPass::NoPassJson));
        assert_eq!(
            parse_files(&[("pass.json".into(), b"{nope".to_vec())], "en", &r),
            Err(NotAPass::Unreadable)
        );
        assert_eq!(
            parse_files(&[("pass.json".into(), b"[1]".to_vec())], "en", &r),
            Err(NotAPass::Unreadable)
        );
        assert_eq!(parse(b"not a zip", "en", &r), Err(NotAPass::NotZip));
        let odd = json!({"boardingPass": {"primaryFields": [3, {"key": "x"}, {"value": {"a": 1}}]}, "barcodes": "no", "relevantDate": "soon", "backgroundColor": "rgb(1,2)"});
        let p = parse_files(&files(odd, &[]), "en", &r).unwrap();
        assert!(p.primary.is_empty() && p.relevant.is_none() && p.background.is_none());
    }

    #[test]
    fn colours_dates_text() {
        assert_eq!(colour("rgb(255, 0, 300)"), Some(0xFFFF_00FF_u32 as i32));
        assert_eq!(colour("#16365C"), Some(0xFF16_365C_u32 as i32));
        assert_eq!(colour(""), None);
        assert_eq!(date("2026-12-05T07:05+10:00"), Some(1_796_418_300_000));
        assert_eq!(date("2026-12-05T07:05:00+1000"), Some(1_796_418_300_000));
        assert_eq!(date("2026-12-05"), None);
        assert_eq!(text(&[0xFE, 0xFF, 0, b'A']), "A");
        assert_eq!(text(&[0xEF, 0xBB, 0xBF, b'B']), "B");
        assert_eq!(
            read_strings("\"a\" = \"1\";\n// note\n\"b\"=\"2\\n3\" ;\"broken\" = \"x\""),
            [("a".into(), "1".into()), ("b".into(), "2\n3".into())]
        );
    }

    #[test]
    fn bundles() {
        let one = zipfile::zip(&files(flight(), &[]), None).unwrap();
        assert_eq!(split_bundle(&one).unwrap().len(), 1);
        let bundle = zipfile::zip(
            &[
                ("a.pkpass".into(), one.clone()),
                ("B.PKPASS".into(), one.clone()),
                ("x.txt".into(), b"x".to_vec()),
            ],
            None,
        )
        .unwrap();
        assert_eq!(split_bundle(&bundle).unwrap().len(), 2);
        let folders = zipfile::zip(
            &[
                ("p1/pass.json".into(), b"{\"generic\":{}}".to_vec()),
                ("p1/logo.png".into(), b"L".to_vec()),
                ("p2/pass.json".into(), b"{}".to_vec()),
            ],
            None,
        )
        .unwrap();
        let passes = split_bundle(&folders).unwrap();
        assert_eq!(passes.len(), 2);
        let r = Region::default();
        assert_eq!(parse(&passes[0], "en", &r).unwrap().logo(), Some(&b"L"[..]));
        assert!(split_bundle(b"nope").is_err());
    }

    #[test]
    fn updates_https_only_and_the_same_pass() {
        let r = Region::default();
        let p = parse_files(&files(flight(), &[]), "en", &r).unwrap();
        let q = update_request(&p, Some(1_797_204_600_000)).unwrap();
        assert_eq!(
            q.url,
            "https://passes.plentyair.example/v1/passes/pass.au.plentyair/PA42-0612"
        );
        assert_eq!(
            q.headers[0],
            ("Authorization".into(), "ApplePass secret-token".into())
        );
        assert_eq!(
            q.headers[1],
            (
                "If-Modified-Since".into(),
                "Sun, 13 Dec 2026 23:30:00 GMT".into()
            )
        );
        let mut local = p.clone();
        local.web_service = "https://192.168.1.10/passes".into();
        assert!(update_request(&local, None).is_none());
        local.web_service = "http://passes.plentyair.example".into();
        assert!(update_request(&local, None).is_none());
        assert_eq!(
            redirect(
                "https://a.example/v1/passes/x/y",
                "https://cdn.example/p.pkpass"
            )
            .as_deref(),
            Some("https://cdn.example/p.pkpass")
        );
        assert_eq!(
            redirect("https://a.example/v1/passes/x/y", "/other").as_deref(),
            Some("https://a.example/other")
        );
        assert_eq!(
            redirect("https://a.example/v1/passes/x/y", "z?q=1").as_deref(),
            Some("https://a.example/v1/passes/x/z?q=1")
        );
        assert_eq!(
            redirect("https://a.example/v1/x", "//cdn.example/p").as_deref(),
            Some("https://cdn.example/p")
        );
        assert!(redirect("https://a.example/v1/x", "http://cdn.example/p").is_none());
        assert!(redirect("https://a.example/v1/x", "https://localhost/p").is_none());
        assert!(redirect("https://a.example/v1/x", "https://10.0.0.2/p").is_none());
        assert!(redirect("https://a.example/v1/x", "https://[::1]/p").is_none());
        assert!(redirect("https://a.example/v1/x", "file:///etc/passwd").is_none());
        assert_eq!(url_encode("a b+c/é"), "a%20b%2Bc%2F%C3%A9");

        let old = zipfile::zip(&files(flight(), &[]), None).unwrap();
        assert_eq!(read_update(&p, &old, 304, b"", "en", &r), Outcome::Same);
        assert_eq!(read_update(&p, &old, 500, b"", "en", &r), Outcome::Cant);
        assert_eq!(read_update(&p, &old, 200, &old, "en", &r), Outcome::Same);
        let mut newer = flight();
        newer["boardingPass"]["headerFields"][0]["value"] = json!("7");
        newer["relevantDate"] = json!("2026-12-14T23:30+10:00");
        let fresh = zipfile::zip(&files(newer.clone(), &[]), None).unwrap();
        let Outcome::Updated(bytes, np) = read_update(&p, &old, 200, &fresh, "en", &r) else {
            panic!()
        };
        assert_eq!(bytes, fresh);
        let mut card = p.to_card("old-file", 0);
        card.pass_hash = "h".into();
        card.note = "mine".into();
        let after = apply_update(&card, &np, "new-file", 0);
        assert_eq!(
            (
                after.where_.as_str(),
                after.pass.as_str(),
                after.pass_hash.as_str(),
                after.note.as_str()
            ),
            ("7", "new-file", "", "mine")
        );
        assert_eq!(after.when_at, Some(1_797_255_000_000));
        newer["serialNumber"] = json!("OTHER");
        let other = zipfile::zip(&files(newer, &[]), None).unwrap();
        assert_eq!(read_update(&p, &old, 200, &other, "en", &r), Outcome::Cant);
        assert_eq!(read_update(&p, &old, 200, b"junk", "en", &r), Outcome::Cant);
    }

    #[test]
    fn when_passes_are_checked() {
        assert!(updates_allowed("any", false) && updates_allowed("wifi", true));
        assert!(!updates_allowed("wifi", false) && !updates_allowed("off", true));
        let now = 1_797_204_600_000;
        let mut c = Card::new("Flight", 0);
        assert!(!checked(&c, now));
        c.pass = "f".into();
        assert!(checked(&c, now));
        c.when_at = Some(now - 3 * 86_400_000);
        assert!(!checked(&c, now));
        c.when_at = Some(now - 86_400_000);
        assert!(checked(&c, now));
        c.owner = "emily".into();
        assert!(!checked(&c, now));
    }
}
