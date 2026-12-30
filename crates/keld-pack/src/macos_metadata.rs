//! Closed XML metadata for the first local macOS bundle.
//!
//! Producer and installed admission share this codec. It deliberately accepts
//! only the XML subset emitted here, with no entity declarations, binary plist,
//! implicit type conversion or duplicate-key normalization.

use std::collections::BTreeMap;
use std::fmt;
use std::fmt::Write as _;
use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt as _;
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest as _, Sha256};

/// Only target admitted by the initial local macOS package contract.
pub const MACOS_LOCAL_TARGET: &str = "macos-arm64";
/// Fixed main executable name recorded in the bundle metadata.
pub const MACOS_HOST_EXECUTABLE: &str = "keld-host";
/// Fixed bundle-relative Bun location; metadata cannot select another runtime.
pub const MACOS_BUN_RELATIVE_PATH: &str = "Contents/Helpers/bun";
/// Fixed bundle-relative application input root.
pub const MACOS_APP_RELATIVE_PATH: &str = "Contents/Resources/app";
/// Maximum encoded local Info.plist size accepted before any parsing.
pub const MAX_MACOS_METADATA_BYTES: usize = 64 * 1024;

/// `JavaScriptCore` settings for the page process, by environment name.
///
/// On a Mac with 16 GB of memory or more, `JavaScriptCore` lets its heap grow up
/// to four times between two collections. Startup garbage then spreads the live
/// objects over blocks that stay partly used, which no later collection returns.
/// The first value selects the growth rule of smaller Macs; the second makes it
/// collect after 50% growth instead of 100%.
///
/// macOS hands a variable with this prefix to the `WebKit` processes, which read
/// it once at their start. Apple does not document the names; `WebKit` logs and
/// skips a name that it does not know. Applications cannot supply entries.
/// `docs/engineering/macos-page-memory.md` has the measurements and the caveats.
/// <https://github.com/WebKit/WebKit/blob/main/Source/JavaScriptCore/runtime/OptionsList.h>
pub const MACOS_PAGE_ENVIRONMENT: [(&str, &str); 2] = [
    ("__XPC_JSC_aggressiveHeapThresholdInMB", "1000000"),
    ("__XPC_JSC_smallHeapGrowthFactor", "1.5"),
];

/// Piece size of [`macos_bun_tree_sha256`]; part of the sealed format.
const BUN_TREE_PIECE_BYTES: u64 = 4 * 1024 * 1024;
const BUN_TREE_WORKERS: usize = 4;

/// The digest that `bunTreeSha256` seals: SHA-256 over the SHA-256 digests of
/// the file's 4 MiB pieces, in file order; the last piece may be shorter.
///
/// Two different files cannot share it without a SHA-256 collision, and unlike
/// one digest over the whole file, several cores can compute it together. The
/// caller compares the file's identity before and after.
///
/// # Errors
///
/// Returns a read failure, including a file that ends before `size` bytes.
pub fn macos_bun_tree_sha256(file: &File, size: u64) -> io::Result<[u8; 32]> {
    let pieces = size.div_ceil(BUN_TREE_PIECE_BYTES);
    let next = AtomicU64::new(0);
    let hash_pieces = || -> io::Result<Vec<(u64, [u8; 32])>> {
        let mut buffer = vec![0_u8; 256 * 1024];
        let mut hashed = Vec::new();
        loop {
            let piece = next.fetch_add(1, Ordering::Relaxed);
            if piece >= pieces {
                return Ok(hashed);
            }
            let mut offset = piece * BUN_TREE_PIECE_BYTES;
            let end = size.min(offset + BUN_TREE_PIECE_BYTES);
            let mut hash = Sha256::new();
            while offset < end {
                let count = usize::try_from(end - offset)
                    .map_or(buffer.len(), |left| left.min(buffer.len()));
                file.read_exact_at(&mut buffer[..count], offset)?;
                hash.update(&buffer[..count]);
                offset += count as u64;
            }
            hashed.push((piece, hash.finalize().into()));
        }
    };
    let mut hashed = std::thread::scope(|scope| {
        // This thread works too, so one that cannot start only costs time.
        let workers: Vec<_> = (1..BUN_TREE_WORKERS)
            .filter_map(|_| {
                std::thread::Builder::new()
                    .spawn_scoped(scope, hash_pieces)
                    .ok()
            })
            .collect();
        let mut hashed = hash_pieces()?;
        for worker in workers {
            hashed.extend(
                worker
                    .join()
                    .map_err(|_| io::Error::other("a hash worker failed"))??,
            );
        }
        Ok::<_, io::Error>(hashed)
    })?;
    hashed.sort_unstable();
    let mut root = Sha256::new();
    for (_, digest) in &hashed {
        root.update(digest);
    }
    Ok(root.finalize().into())
}

const XML_HEADER: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>";
const XML_DOCTYPE: &str = "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">";
// XML 1.0 production S, not Unicode's broader whitespace class.
const XML_WHITESPACE: [char; 4] = [' ', '\t', '\r', '\n'];

/// Metadata sealed by the outer application signature.
///
/// These values establish package consistency only. The caller separately
/// validates the canonical application ID through its existing identity owner;
/// neither this codec nor a valid digest authenticates a publisher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacosBundleMetadata {
    /// Application identifier, subject to the existing canonical-ID predicate.
    pub app_id: String,
    /// User-visible application name.
    pub name: String,
    /// Three-component numeric release version.
    pub version: String,
    /// One to three numeric build-version components.
    pub bundle_version: String,
    /// One to three numeric minimum-macOS components.
    pub minimum_system_version: String,
    /// The bundled executable is a compiled main (GH-1704 D-2), not the pinned Bun.
    /// Pack fills it.
    pub compiled_main: bool,
    /// Exact bytes of the bundled Bun executable, as [`macos_bun_tree_sha256`]
    /// digests them. Pack fills it from the sealed file, after it compared that
    /// file with the separately qualified input.
    pub bun_tree_sha256: [u8; 32],
    /// Exact bytes of `keld.boot.json`, which names the digests of the
    /// permissions and of the file list. Pack fills it from the sealed file.
    pub boot_sha256: [u8; 32],
    /// Exact bytes of the fixed app.icns resource, when there is one. Pack
    /// fills it from the sealed file.
    pub icon_sha256: Option<[u8; 32]>,
}

/// A bounded local bundle metadata refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacosMetadataError {
    detail: &'static str,
}

impl MacosMetadataError {
    /// Stable diagnostic identifier.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        "KELD-PACK-013"
    }
}

impl fmt::Display for MacosMetadataError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "KELD-PACK-013: invalid local macOS bundle metadata ({}). Rebuild the application with the supported macOS packager; do not edit its sealed Info.plist.",
            self.detail
        )
    }
}

impl std::error::Error for MacosMetadataError {}

fn invalid(detail: &'static str) -> MacosMetadataError {
    MacosMetadataError { detail }
}

impl MacosBundleMetadata {
    /// Validates the representation owned by Apple's metadata fields.
    ///
    /// Canonical KELD application identity and executable deployment floors are
    /// separate caller-owned predicates and cannot be inferred from this check.
    ///
    /// # Errors
    ///
    /// Refuses invalid strings, Apple identifier characters or numeric versions.
    pub fn validate(&self) -> Result<(), MacosMetadataError> {
        if !valid_text(&self.name, 255)
            || !valid_text(&self.app_id, 255)
            || !self
                .app_id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.'))
        {
            return Err(invalid("invalid application name or bundle identifier"));
        }
        // Current Apple Bundle Resources documents one to three numeric build
        // components and exactly three short-version components. No suffix or
        // extra component is silently removed.
        if !numeric_version(&self.version, 3, 3)
            || !numeric_version(&self.bundle_version, 1, 3)
            || !numeric_version(&self.minimum_system_version, 1, 3)
        {
            return Err(invalid("invalid release, build or minimum-system version"));
        }
        Ok(())
    }

    /// Emits the bounded XML representation consumed by installed admission.
    ///
    /// # Errors
    ///
    /// Refuses metadata that fails the representation rules in `Self::validate`.
    pub fn to_plist(&self) -> Result<Vec<u8>, MacosMetadataError> {
        self.validate()?;
        let mut xml = format!("{XML_HEADER}\n{XML_DOCTYPE}\n<plist version=\"1.0\">\n<dict>\n");
        for (key, value) in [
            ("CFBundlePackageType", "APPL"),
            ("CFBundleExecutable", MACOS_HOST_EXECUTABLE),
            ("CFBundleIdentifier", self.app_id.as_str()),
            ("CFBundleName", self.name.as_str()),
            ("CFBundleShortVersionString", self.version.as_str()),
            ("CFBundleVersion", self.bundle_version.as_str()),
            (
                "LSMinimumSystemVersion",
                self.minimum_system_version.as_str(),
            ),
        ] {
            emit_string(&mut xml, key, value);
        }
        if self.icon_sha256.is_some() {
            emit_string(&mut xml, "CFBundleIconFile", "app.icns");
        }
        xml.push_str("<key>LSEnvironment</key><dict>\n");
        for (key, value) in MACOS_PAGE_ENVIRONMENT {
            emit_string(&mut xml, key, value);
        }
        xml.push_str("</dict>\n");
        // Schema 3 is the compiled variant. Schema 2 stays the ordinary package.
        xml.push_str("<key>KELDLocalBundle</key><dict>\n");
        if self.compiled_main {
            xml.push_str("<key>schema</key><integer>3</integer>\n");
            emit_string(&mut xml, "main", "compiled");
        } else {
            xml.push_str("<key>schema</key><integer>2</integer>\n");
        }
        emit_string(&mut xml, "target", MACOS_LOCAL_TARGET);
        for (key, sha256) in [
            ("bunTreeSha256", Some(&self.bun_tree_sha256)),
            ("bootSha256", Some(&self.boot_sha256)),
            ("iconSha256", self.icon_sha256.as_ref()),
        ] {
            let Some(sha256) = sha256 else { continue };
            let mut digest = String::with_capacity(64);
            for byte in sha256 {
                // Formatting into a String cannot fail.
                let _ = write!(&mut digest, "{byte:02x}");
            }
            emit_string(&mut xml, key, &digest);
        }
        xml.push_str("</dict>\n</dict>\n</plist>\n");
        if xml.len() > MAX_MACOS_METADATA_BYTES {
            return Err(invalid("Info.plist exceeds its byte bound"));
        }
        Ok(xml.into_bytes())
    }

    /// Parses the closed producer representation without normalizing duplicates.
    ///
    /// Only string, unsigned integer and dictionary values are representable.
    /// No DTD is loaded; only the exact inert Apple declaration is recognized.
    ///
    /// # Errors
    ///
    /// Refuses oversized, malformed, duplicate, unknown, missing or wrongly typed
    /// metadata, unsupported local schema/target, or invalid field representations.
    pub fn from_plist(bytes: &[u8]) -> Result<Self, MacosMetadataError> {
        if bytes.len() > MAX_MACOS_METADATA_BYTES {
            return Err(invalid("Info.plist exceeds its byte bound"));
        }
        let text = std::str::from_utf8(bytes).map_err(|_| invalid("Info.plist is not UTF-8"))?;
        let mut parser = Parser {
            rest: text.strip_prefix(XML_HEADER).unwrap_or(text),
        };
        parser.consume(XML_DOCTYPE);
        parser.expect("<plist version=\"1.0\">")?;
        let mut fields = parser.dictionary(0)?;
        parser.expect("</plist>")?;
        if !parser.rest.trim_start_matches(XML_WHITESPACE).is_empty() {
            return Err(invalid("unexpected content after plist"));
        }
        if take_text(&mut fields, "CFBundlePackageType")? != "APPL"
            || take_text(&mut fields, "CFBundleExecutable")? != MACOS_HOST_EXECUTABLE
        {
            return Err(invalid(
                "bundle kind or executable is not the fixed application shape",
            ));
        }
        let Some(Value::Dictionary(mut environment)) = fields.remove("LSEnvironment") else {
            return Err(invalid("page process environment is missing"));
        };
        for (key, value) in MACOS_PAGE_ENVIRONMENT {
            if take_text(&mut environment, key)? != value {
                return Err(invalid("page process environment has another value"));
            }
        }
        if !environment.is_empty() {
            return Err(invalid("unknown page process environment entry"));
        }
        let Some(Value::Dictionary(mut local)) = fields.remove("KELDLocalBundle") else {
            return Err(invalid(
                "local bundle record is missing or is not a dictionary",
            ));
        };
        let compiled_main = match local.remove("schema") {
            Some(Value::Integer(2)) => false,
            Some(Value::Integer(3)) if take_text(&mut local, "main")? == "compiled" => true,
            _ => return Err(invalid("unsupported local schema")),
        };
        if take_text(&mut local, "target")? != MACOS_LOCAL_TARGET {
            return Err(invalid("unsupported local target"));
        }
        let bun_tree_sha256 = parse_digest(&take_text(&mut local, "bunTreeSha256")?)?;
        let boot_sha256 = parse_digest(&take_text(&mut local, "bootSha256")?)?;
        let icon_sha256 = if local.contains_key("iconSha256") {
            Some(parse_digest(&take_text(&mut local, "iconSha256")?)?)
        } else {
            None
        };
        if !local.is_empty() {
            return Err(invalid("unknown local bundle field"));
        }
        match (fields.remove("CFBundleIconFile"), icon_sha256) {
            (None, None) => {}
            (Some(Value::Text(value)), Some(_)) if value == "app.icns" => {}
            _ => {
                return Err(invalid(
                    "icon must be the fixed app.icns resource with its digest",
                ));
            }
        }
        let metadata = Self {
            app_id: take_text(&mut fields, "CFBundleIdentifier")?,
            name: take_text(&mut fields, "CFBundleName")?,
            version: take_text(&mut fields, "CFBundleShortVersionString")?,
            bundle_version: take_text(&mut fields, "CFBundleVersion")?,
            minimum_system_version: take_text(&mut fields, "LSMinimumSystemVersion")?,
            compiled_main,
            bun_tree_sha256,
            boot_sha256,
            icon_sha256,
        };
        if !fields.is_empty() {
            return Err(invalid("unknown top-level bundle field"));
        }
        metadata.validate()?;
        Ok(metadata)
    }
}

fn valid_text(value: &str, maximum: usize) -> bool {
    !value.is_empty()
        && value.len() <= maximum
        && value.chars().all(|character| {
            !character.is_control() && character != '\u{fffe}' && character != '\u{ffff}'
        })
}

fn numeric_version(value: &str, minimum: usize, maximum: usize) -> bool {
    if value.is_empty() || value.len() > 128 {
        return false;
    }
    let components = value.split('.');
    let count = components.clone().count();
    (minimum..=maximum).contains(&count)
        && components.clone().all(|component| {
            !component.is_empty() && component.bytes().all(|byte| byte.is_ascii_digit())
        })
}

fn emit_string(xml: &mut String, key: &str, value: &str) {
    xml.push_str("<key>");
    xml.push_str(key);
    xml.push_str("</key><string>");
    for character in value.chars() {
        match character {
            '&' => xml.push_str("&amp;"),
            '<' => xml.push_str("&lt;"),
            '>' => xml.push_str("&gt;"),
            '"' => xml.push_str("&quot;"),
            '\'' => xml.push_str("&apos;"),
            _ => xml.push(character),
        }
    }
    xml.push_str("</string>\n");
}

fn parse_digest(value: &str) -> Result<[u8; 32], MacosMetadataError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(invalid(
            "sealed digest must be 64 lowercase hexadecimal digits",
        ));
    }
    let mut digest = [0_u8; 32];
    for (index, chunk) in value.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let text =
            std::str::from_utf8(chunk).map_err(|_| invalid("invalid sealed digest encoding"))?;
        digest[index] =
            u8::from_str_radix(text, 16).map_err(|_| invalid("invalid sealed digest encoding"))?;
    }
    Ok(digest)
}

enum Value {
    Text(String),
    Integer(u64),
    Dictionary(BTreeMap<String, Self>),
}

fn take_text(
    fields: &mut BTreeMap<String, Value>,
    key: &str,
) -> Result<String, MacosMetadataError> {
    match fields.remove(key) {
        Some(Value::Text(value)) => Ok(value),
        _ => Err(invalid(
            "required string field is missing or has another type",
        )),
    }
}

struct Parser<'a> {
    rest: &'a str,
}

impl Parser<'_> {
    fn consume(&mut self, token: &str) -> bool {
        self.rest = self.rest.trim_start_matches(XML_WHITESPACE);
        if let Some(rest) = self.rest.strip_prefix(token) {
            self.rest = rest;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &str) -> Result<(), MacosMetadataError> {
        if self.consume(token) {
            Ok(())
        } else {
            Err(invalid("malformed or unsupported XML structure"))
        }
    }

    fn element_text(&mut self, opening: &str, closing: &str) -> Result<String, MacosMetadataError> {
        self.expect(opening)?;
        let end = self
            .rest
            .find(closing)
            .ok_or_else(|| invalid("unterminated XML value"))?;
        let raw = &self.rest[..end];
        if raw.contains('<') || raw.contains("]]>") {
            return Err(invalid("nested markup in text is forbidden"));
        }
        let decoded = decode_entities(raw)?;
        self.rest = &self.rest[end + closing.len()..];
        Ok(decoded)
    }

    fn dictionary(&mut self, depth: usize) -> Result<BTreeMap<String, Value>, MacosMetadataError> {
        if depth > 1 {
            return Err(invalid("metadata nesting exceeds the closed schema"));
        }
        self.expect("<dict>")?;
        let mut fields = BTreeMap::new();
        loop {
            if self.consume("</dict>") {
                return Ok(fields);
            }
            if fields.len() == 16 {
                return Err(invalid("too many metadata fields"));
            }
            let key = self.element_text("<key>", "</key>")?;
            if !valid_text(&key, 128) || fields.contains_key(&key) {
                return Err(invalid("empty, invalid or duplicate metadata key"));
            }
            let value = if self.rest.trim_start().starts_with("<string>") {
                Value::Text(self.element_text("<string>", "</string>")?)
            } else if self.rest.trim_start().starts_with("<integer>") {
                let text = self.element_text("<integer>", "</integer>")?;
                if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(invalid("invalid unsigned metadata integer"));
                }
                Value::Integer(
                    text.parse()
                        .map_err(|_| invalid("metadata integer overflow"))?,
                )
            } else if self.rest.trim_start().starts_with("<dict>") {
                Value::Dictionary(self.dictionary(depth + 1)?)
            } else {
                return Err(invalid("unsupported metadata value type"));
            };
            fields.insert(key, value);
        }
    }
}

fn decode_entities(raw: &str) -> Result<String, MacosMetadataError> {
    let mut decoded = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(position) = rest.find('&') {
        decoded.push_str(&rest[..position]);
        rest = &rest[position..];
        let mut matched = false;
        for (entity, character) in [
            ("&amp;", '&'),
            ("&lt;", '<'),
            ("&gt;", '>'),
            ("&quot;", '"'),
            ("&apos;", '\''),
        ] {
            if let Some(suffix) = rest.strip_prefix(entity) {
                decoded.push(character);
                rest = suffix;
                matched = true;
                break;
            }
        }
        if !matched {
            return Err(invalid("unsupported or unterminated XML entity"));
        }
    }
    decoded.push_str(rest);
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::FileExt as _;

    use sha2::{Digest as _, Sha256};

    use super::{MAX_MACOS_METADATA_BYTES, MacosBundleMetadata, macos_bun_tree_sha256};

    #[test]
    fn bun_tree_digest_covers_every_byte_in_order() {
        const PIECE: usize = 4 * 1024 * 1024;
        let bytes: Vec<u8> = (0..PIECE * 6 + 7)
            .map(|index| u8::try_from(index / 4096 % 251).expect("below 251"))
            .collect();
        let file = tempfile::tempfile().expect("fixture file");
        file.write_all_at(&bytes, 0).expect("fixture bytes");
        let size = bytes.len() as u64;
        // Written out here, so that a change of the sealed format is noticed.
        let mut root = Sha256::new();
        for piece in bytes.chunks(PIECE) {
            root.update(Sha256::digest(piece));
        }
        let expected: [u8; 32] = root.finalize().into();
        assert_eq!(
            macos_bun_tree_sha256(&file, size).expect("digest"),
            expected
        );

        for offset in [0, PIECE - 1, PIECE, PIECE * 3 + 5, bytes.len() - 1] {
            let changed = [bytes[offset] ^ 1];
            file.write_all_at(&changed, offset as u64).expect("change");
            assert_ne!(
                macos_bun_tree_sha256(&file, size).expect("digest"),
                expected,
                "byte {offset}"
            );
            file.write_all_at(&bytes[offset..=offset], offset as u64)
                .expect("restore");
        }
        assert!(
            macos_bun_tree_sha256(&file, size + 1).is_err(),
            "short file"
        );
        assert_ne!(
            macos_bun_tree_sha256(&file, size - 1).expect("digest"),
            expected
        );
    }

    fn metadata() -> MacosBundleMetadata {
        MacosBundleMetadata {
            app_id: "org.example.local".to_owned(),
            name: "A & B <Local> \"quoted\" 'name'".to_owned(),
            version: "1.2.3".to_owned(),
            bundle_version: "4".to_owned(),
            minimum_system_version: "13.0".to_owned(),
            compiled_main: false,
            bun_tree_sha256: [0xab; 32],
            boot_sha256: [0xcd; 32],
            icon_sha256: Some([0xef; 32]),
        }
    }

    fn encoded() -> String {
        String::from_utf8(metadata().to_plist().expect("valid fixture")).expect("UTF-8")
    }

    #[test]
    fn emits_fixed_layout_and_exact_closed_runtime_record() {
        let xml = encoded();
        assert!(xml.contains("<key>CFBundleExecutable</key><string>keld-host</string>"));
        assert!(xml.contains("<key>schema</key><integer>2</integer>"));
        assert!(xml.contains("<key>target</key><string>macos-arm64</string>"));
        for (key, digits) in [
            ("bunTreeSha256", "ab"),
            ("bootSha256", "cd"),
            ("iconSha256", "ef"),
        ] {
            assert!(xml.contains(&format!(
                "<key>{key}</key><string>{}</string>",
                digits.repeat(32)
            )));
        }
        assert!(xml.contains("A &amp; B &lt;Local&gt; &quot;quoted&quot; &apos;name&apos;"));
        assert_eq!(
            MacosBundleMetadata::from_plist(xml.as_bytes()),
            Ok(metadata())
        );
    }

    #[test]
    fn independently_written_metadata_parses_without_producer_oracle() {
        let bytes = br#"<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>org.example.fixture</string>
<key>CFBundleName</key><string>Fixture</string>
<key>CFBundleExecutable</key><string>keld-host</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>0</string>
<key>LSMinimumSystemVersion</key><string>13</string>
<key>LSEnvironment</key><dict>
<key>__XPC_JSC_smallHeapGrowthFactor</key><string>1.5</string>
<key>__XPC_JSC_aggressiveHeapThresholdInMB</key><string>1000000</string>
</dict>
<key>KELDLocalBundle</key><dict>
<key>bunTreeSha256</key><string>0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef</string>
<key>bootSha256</key><string>fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210</string>
<key>target</key><string>macos-arm64</string><key>schema</key><integer>2</integer>
</dict></dict></plist>"#;
        let parsed = MacosBundleMetadata::from_plist(bytes).expect("independent literal");
        assert_eq!(parsed.app_id, "org.example.fixture");
        assert_eq!(parsed.version, "0.1.0");
        assert_eq!(
            parsed.bun_tree_sha256[0..8],
            [1, 35, 69, 103, 137, 171, 205, 239]
        );
        assert_eq!(parsed.boot_sha256[0..4], [0xfe, 0xdc, 0xba, 0x98]);
        assert_eq!(parsed.icon_sha256, None);
    }

    #[test]
    fn a_compiled_main_is_its_own_closed_variant() {
        let mut compiled = metadata();
        compiled.compiled_main = true;
        let xml = String::from_utf8(compiled.to_plist().expect("valid fixture")).expect("UTF-8");
        assert_eq!(
            xml,
            encoded().replace(
                "<integer>2</integer>",
                "<integer>3</integer>\n<key>main</key><string>compiled</string>"
            )
        );
        assert_eq!(
            MacosBundleMetadata::from_plist(xml.as_bytes()),
            Ok(compiled)
        );
    }

    #[test]
    fn single_fault_metadata_controls_refuse_before_facts() {
        let xml = encoded();
        for (from, to) in [
            ("<integer>2</integer>", "<string>2</string>"),
            ("<integer>2</integer>", "<integer>1</integer>"),
            // A changed schema alone does not turn one variant into the other.
            ("<integer>2</integer>", "<integer>3</integer>"),
            (
                "<integer>2</integer>",
                "<integer>2</integer><key>main</key><string>compiled</string>",
            ),
            (
                "<integer>2</integer>",
                "<integer>3</integer><key>main</key><string>ordinary</string>",
            ),
            ("<key>bootSha256</key>", "<key>bootDigest</key>"),
            ("<key>bunTreeSha256</key>", "<key>bunTree</key>"),
            ("<string>cdcd", "<string>CDCD"),
            // An icon without its digest, and a digest without its icon.
            ("<key>iconSha256</key>", "<key>iconDigest</key>"),
            ("<key>CFBundleIconFile</key><string>app.icns</string>", ""),
            (
                "<integer>2</integer>",
                "<integer>18446744073709551616</integer>",
            ),
            ("<string>macos-arm64</string>", "<string>macos-x64</string>"),
            ("<string>keld-host</string>", "<string>../other</string>"),
            ("<string>APPL</string>", "<string>BNDL</string>"),
            ("<string>app.icns</string>", "<string>../icon.icns</string>"),
            (
                "<key>schema</key>",
                "<key>schema</key><integer>1</integer><key>schema</key>",
            ),
            (
                "<key>schema</key>",
                "<key>extra</key><integer>1</integer><key>schema</key>",
            ),
            (
                "<key>CFBundleName</key>",
                "<key>CFBundleName</key><string>duplicate</string><key>CFBundleName</key>",
            ),
            ("<key>KELDLocalBundle</key>", "<key>OtherRecord</key>"),
            // The page process environment is fixed: no other name or value.
            ("<key>LSEnvironment</key>", "<key>OtherRecord</key>"),
            ("<string>1000000</string>", "<string>1</string>"),
            (
                "<key>LSEnvironment</key><dict>",
                "<key>LSEnvironment</key><dict><key>DYLD_INSERT_LIBRARIES</key><string>/x</string>",
            ),
            (
                "<key>__XPC_JSC_smallHeapGrowthFactor</key><string>1.5</string>",
                "",
            ),
            ("<string>1.2.3</string>", "<string>1.2.3-beta</string>"),
            ("<string>4</string>", "<string>4.0.0.1</string>"),
            ("&amp;", "&unknown;"),
        ] {
            let broken = xml.replacen(from, to, 1);
            assert_ne!(broken, xml, "mutation must change the fixture");
            let error = MacosBundleMetadata::from_plist(broken.as_bytes())
                .expect_err("single-fault mutation must refuse");
            assert_eq!(error.code(), "KELD-PACK-013", "{from} -> {to}");
        }
    }

    #[test]
    fn bounded_parser_rejects_truncation_trailing_data_entities_and_deep_values() {
        let xml = encoded();
        for length in [0, 1, xml.len() / 2, xml.len() - 10] {
            assert!(MacosBundleMetadata::from_plist(&xml.as_bytes()[..length]).is_err());
        }
        assert!(MacosBundleMetadata::from_plist(format!("{xml}junk").as_bytes()).is_err());
        assert!(
            MacosBundleMetadata::from_plist(&vec![b' '; MAX_MACOS_METADATA_BYTES + 1]).is_err()
        );
        assert!(MacosBundleMetadata::from_plist(b"<!DOCTYPE plist [<!ENTITY bad SYSTEM 'file:///etc/passwd'>]><plist version=\"1.0\"><dict></dict></plist>").is_err());
        let nested = xml.replace(
            "<integer>2</integer>",
            "<dict><key>a</key><dict></dict></dict>",
        );
        assert!(MacosBundleMetadata::from_plist(nested.as_bytes()).is_err());
    }

    #[test]
    fn trailing_non_xml_whitespace_is_content_not_padding() {
        let xml = encoded();
        for suffix in [
            "\u{000b}", "\u{000c}", "\u{0085}", "\u{00a0}", "\u{2003}", "\u{2028}", "\u{3000}",
        ] {
            let input = format!("{xml} {suffix}\r\n");
            let error = MacosBundleMetadata::from_plist(input.as_bytes())
                .expect_err("non-XML trailing content must refuse");
            assert_eq!(error.code(), "KELD-PACK-013", "suffix {suffix:?}");
        }
    }

    #[test]
    fn xml_padding_and_unicode_field_text_remain_distinct() {
        let mut wanted = metadata();
        wanted.name = "Editor\u{00a0}\u{2003}\u{3000}".to_owned();
        let xml = String::from_utf8(wanted.to_plist().expect("valid name")).expect("UTF-8");
        for suffix in ["", " ", "\t", "\r", "\n", " \t\r\n"] {
            assert_eq!(
                MacosBundleMetadata::from_plist(format!("{xml}{suffix}").as_bytes()),
                Ok(wanted.clone())
            );
        }
    }

    #[test]
    fn invalid_authoring_values_cannot_be_emitted() {
        for name in ["", "bad\nname", "bad\0name"] {
            let mut value = metadata();
            value.name = name.to_owned();
            assert!(value.to_plist().is_err());
        }
        for version in ["1", "1.2", "1.2.3.4", "1.2.-3", "1.2.3a1", "1..3"] {
            let mut value = metadata();
            value.version = version.to_owned();
            assert!(value.to_plist().is_err());
        }
        let mut value = metadata();
        value.app_id = "org.example/escape".to_owned();
        assert!(value.to_plist().is_err());
    }
}
