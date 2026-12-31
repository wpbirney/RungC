use idec_cc::{compile, project, verify};
use std::{fs, path::Path};

#[test]
#[ignore = "requires previously converted WindLDR projects under .local/verified"]
fn saved_conversions() {
    for p in fs::read_dir("examples").unwrap() {
        let source = p.unwrap().path();
        if source.extension().is_none_or(|x| x != "fc") {
            continue;
        }
        let name = source.file_stem().unwrap().to_str().unwrap();
        let path = Path::new(".local/verified").join(format!("{name}.validated.pjw"));
        let p = compile(&fs::read_to_string(&source).unwrap()).unwrap();
        let files = project::members(fs::File::open(path).unwrap()).unwrap();
        verify::check(&files, &p).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}
