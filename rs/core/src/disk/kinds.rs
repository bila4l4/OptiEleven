//! What a file is, by its ending.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Videos,
    Pictures,
    Music,
    Documents,
    /// Zipped ones, and pictures of disks.
    Packed,
    Programs,
    /// The large files that games are made of.
    Games,
    Others,
}

const ENDINGS: [(Kind, &[&str]); 7] = [
    (Kind::Videos, &["mp4", "mkv", "avi", "mov", "wmv", "webm", "m4v", "mpg", "mpeg", "ts", "flv"]),
    (
        Kind::Pictures,
        &[
            "jpg", "jpeg", "png", "gif", "bmp", "webp", "heic", "avif", "tif", "tiff", "psd",
            "raw", "cr2", "nef", "arw", "dng", "svg", "ico",
        ],
    ),
    (Kind::Music, &["mp3", "flac", "wav", "m4a", "ogg", "wma", "aac", "opus"]),
    (
        Kind::Documents,
        &[
            "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "csv", "odt", "epub", "md",
            "rtf", "one",
        ],
    ),
    (Kind::Packed, &["zip", "rar", "7z", "gz", "tar", "iso", "img", "xz", "cab", "vhd", "vhdx"]),
    (Kind::Programs, &["exe", "dll", "msi", "msix", "appx", "sys", "msixbundle", "appxbundle"]),
    (
        Kind::Games,
        &[
            "pak", "ucas", "utoc", "vpk", "bsa", "ba2", "bundle", "assets", "rpf", "forge", "wad",
            "pck", "bnk", "wem", "resource", "ress", "archive", "psarc", "dat",
        ],
    ),
];

impl Kind {
    pub const ALL: [Self; 8] = [
        Self::Videos,
        Self::Pictures,
        Self::Music,
        Self::Documents,
        Self::Packed,
        Self::Programs,
        Self::Games,
        Self::Others,
    ];

    pub fn of(name: &str) -> Self {
        let Some((_, end)) = name.rsplit_once('.') else { return Self::Others };
        let is = |all: &[&str]| all.iter().any(|one| end.eq_ignore_ascii_case(one));
        ENDINGS.iter().find(|(_, all)| is(all)).map_or(Self::Others, |(kind, _)| *kind)
    }

    /// In Spanish.
    pub fn name(self) -> &'static str {
        match self {
            Self::Videos => "Vídeos",
            Self::Pictures => "Imágenes",
            Self::Music => "Música",
            Self::Documents => "Documentos",
            Self::Packed => "Comprimidos",
            Self::Programs => "Programas",
            Self::Games => "Datos de juegos",
            Self::Others => "Otros",
        }
    }
}
