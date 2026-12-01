use adblock::lists::{FilterSet, ParseOptions};
fn main() {
    let source=include_str!("../fixture.txt");
    let mut set=FilterSet::new(true);
    for filter in source.lines() {
        set.add_filter(filter,ParseOptions::default()).expect("invalid fixture rule");
    }
    let (rules,converted)=set.into_content_blocking().expect("conversion failed");
    assert_eq!(converted.len(),source.lines().count(),"untranslated fixture rule");
    println!("{}",serde_json::to_string_pretty(&rules).unwrap());
}
