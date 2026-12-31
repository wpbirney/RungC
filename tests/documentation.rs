use idec_cc::backend;

#[test]
fn rungc_examples_and_listings() {
    for (path, markdown) in [
        ("README.md", include_str!("../README.md")),
        (
            "docs/getting-started.md",
            include_str!("../docs/getting-started.md"),
        ),
        ("docs/language.md", include_str!("../docs/language.md")),
    ] {
        let mut lines = markdown.lines().enumerate();
        let mut listing = None;
        let mut examples = 0;
        while let Some((index, fence)) = lines.next() {
            if !matches!(fence, "```c" | "```ladder") {
                continue;
            }

            let location = format!("{path}:{}", index + 1);
            let mut block = String::new();
            loop {
                let (_, line) = lines
                    .next()
                    .unwrap_or_else(|| panic!("{location} unclosed fence"));
                if line == "```" {
                    break;
                }
                block.push_str(line);
                block.push('\n');
            }

            if fence == "```c" {
                let (_, program) =
                    backend::compile(&block).unwrap_or_else(|err| panic!("{location} {err}"));
                program
                    .build()
                    .unwrap_or_else(|err| panic!("{location} {err}"));
                listing = Some(program.listing());
                examples += 1;
            } else {
                assert_eq!(
                    listing.take().as_deref(),
                    Some(block.as_str()),
                    "{location}"
                );
            }
        }
        assert!(examples > 0, "{path} has no RungC examples");
    }
}
