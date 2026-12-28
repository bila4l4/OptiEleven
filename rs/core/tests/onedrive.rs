use std::fs;
use std::process::Command;

use optieleven_core::real::onedrive_block;

#[test]
fn what_would_be_lost_without_onedrive() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("OneDrive");
    let documents = folder.path().join("Documents");
    fs::create_dir_all(root.join("a").join("b")).unwrap();
    let file = root.join("a").join("b").join("photo.jpg");
    fs::write(&file, "x").unwrap();
    let block = |root, folder| onedrive_block(&[root], &[folder]);

    assert_eq!(block(root.clone(), documents.clone()), None);
    // a folder with a similar name is another folder
    assert_eq!(block(root.clone(), folder.path().join("OneDrive 2")), None);
    assert_eq!(block(folder.path().join("missing"), documents.clone()), None);

    // Documents lives inside, also with other capitals
    let inside = folder.path().join("ONEDRIVE").join("Documents");
    assert!(block(root.clone(), inside).unwrap().contains("Documentos"));

    // a file that is only in the cloud
    let done = Command::new("attrib").arg("+o").arg(&file).status().unwrap();
    assert!(done.success());
    assert!(block(root, documents).unwrap().contains("nube"));
}
