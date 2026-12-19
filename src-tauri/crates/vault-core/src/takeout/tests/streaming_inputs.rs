//! Bound preview memory and publish only verified quarantine entries.
use super::*;
use std::io::Write;


#[test]
fn bounded_input_quarantine_preserves_the_previous_copy_on_crc_failure() {
    let dir = tempdir().unwrap();
    let archive = dir.path().join("review.zip");
    let paths = sample_paths(dir.path());
    let entry = "Chrome/History-extra.json";
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file(entry, zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(b"new bytes").unwrap();
    let mut bytes = zip.finish().unwrap().into_inner();
    let central = bytes.windows(4).position(|b| b == b"PK\x01\x02").unwrap();
    bytes[central + 16..central + 20].fill(0);
    fs::write(&archive, bytes).unwrap();
    let destination = paths.quarantine_dir.join("review").join(entry);
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    fs::write(&destination, b"verified").unwrap();
    let file = TakeoutFile { path: entry.into(), from_zip: true };
    assert!(
        inspect::quarantine_takeout_file(&paths, &archive, &file, &vault_store::CancelToken::new())
            .is_err()
    );
    assert_eq!(fs::read(&destination).unwrap(), b"verified");
    assert_eq!(fs::read_dir(destination.parent().unwrap()).unwrap().count(), 1);
}
