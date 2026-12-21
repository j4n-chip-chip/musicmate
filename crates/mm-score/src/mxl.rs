//! `.mxl`: a zip holding the MusicXML file and a small index pointing to it.

use crate::Error;
use crate::xml;
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;

/// Bigger than any real score; stops zip bombs from filling the memory.
const MAX_SIZE: u64 = 64 * 1024 * 1024;
const CONTAINER: &str = "META-INF/container.xml";

fn zerr(e: impl std::fmt::Display) -> Error {
    Error::Zip(e.to_string())
}

pub(crate) fn unzip(bytes: &[u8]) -> Result<String, Error> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(zerr)?;
    let main = match read(&mut archive, CONTAINER) {
        Ok(c) => xml::parse(&c)?
            .child("rootfiles")
            .and_then(|r| r.child("rootfile"))
            .and_then(|r| r.attr("full-path"))
            .map(str::to_string)
            .ok_or_else(|| Error::Zip("container.xml names no score".into()))?,
        // Some programs leave the index out: take the first score file.
        Err(_) => archive
            .file_names()
            .filter_map(Result::ok)
            .find(|n| {
                !n.starts_with("META-INF") && (n.ends_with(".xml") || n.ends_with(".musicxml"))
            })
            .map(|n| n.to_string())
            .ok_or_else(|| Error::Zip("no score inside".into()))?,
    };
    read(&mut archive, &main)
}

fn read(archive: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Result<String, Error> {
    let file = archive.by_name(name).map_err(zerr)?;
    let mut text = String::new();
    file.take(MAX_SIZE)
        .read_to_string(&mut text)
        .map_err(zerr)?;
    Ok(text)
}

pub(crate) fn zip(musicxml: &str) -> Result<Vec<u8>, Error> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let deflated =
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    w.start_file("mimetype", stored).map_err(zerr)?;
    w.write_all(b"application/vnd.recordare.musicxml")
        .map_err(zerr)?;
    w.start_file(CONTAINER, deflated).map_err(zerr)?;
    w.write_all(br#"<?xml version="1.0" encoding="UTF-8"?>
<container><rootfiles><rootfile full-path="score.musicxml" media-type="application/vnd.recordare.musicxml+xml"/></rootfiles></container>
"#).map_err(zerr)?;
    w.start_file("score.musicxml", deflated).map_err(zerr)?;
    w.write_all(musicxml.as_bytes()).map_err(zerr)?;
    Ok(w.finish().map_err(zerr)?.into_inner())
}
