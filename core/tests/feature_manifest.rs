//! Phase 15.B: `ummp-mod.toml` model and validation.

use ummp_core::feature::{
    dependants, java_string, json_string, validate, FeatureError, FeatureKind, ModManifest,
};

const HEAD: &str = r#"
loader = "fabric"
minecraft = "1.21.1"
mod_id = "demo_widget"
name = "Demo Widget"
package = "com.example.demowidget"
main_class = "DemoWidget"
"#;

fn manifest(mc: &str, features: &str) -> ModManifest {
    let text = format!("{}\n{features}", HEAD.replace("1.21.1", mc));
    toml::from_str(&text).unwrap()
}

fn err(m: &ModManifest) -> String {
    validate(m).unwrap_err().to_string()
}

#[test]
fn rejects_out_of_range_per_era() {
    let m = manifest(
        "1.21.1",
        "[[feature]]\nkind = \"block\"\nid = \"ruby_block\"\n[feature.props]\nlight = 16\n",
    );
    let e = err(&m);
    assert!(e.contains("ruby_block") && e.contains("light"), "{e}");
    let ok = manifest(
        "1.21.1",
        "[[feature]]\nkind = \"block\"\nid = \"ruby_block\"\n[feature.props]\nlight = 15\n",
    );
    validate(&ok).unwrap();
}

#[test]
fn stack_size_99_only_from_1_20_5() {
    let item = "[[feature]]\nkind = \"item\"\nid = \"ruby\"\n[feature.props]\nstack_size = 99\n";
    assert!(err(&manifest("1.20.4", item)).contains("stack_size"));
    validate(&manifest("1.20.5", item)).unwrap();
    let too_big = item.replace("99", "100");
    assert!(err(&manifest("1.21.1", &too_big)).contains("stack_size"));
}

#[test]
fn durability_forces_stack_one() {
    let m = manifest("1.21.1", "[[feature]]\nkind = \"item\"\nid = \"ruby_sword\"\n[feature.props]\ndurability = 250\nstack_size = 16\n");
    assert!(err(&m).contains("durability"));
    let ok = manifest("1.21.1", "[[feature]]\nkind = \"item\"\nid = \"ruby_sword\"\n[feature.props]\ndurability = 250\nstack_size = 1\n");
    validate(&ok).unwrap();
}

#[test]
fn unknown_property_named_in_error() {
    let m = manifest(
        "1.21.1",
        "[[feature]]\nkind = \"item\"\nid = \"ruby\"\n[feature.props]\nshiny = true\n",
    );
    let e = err(&m);
    assert!(e.contains("ruby") && e.contains("shiny"), "{e}");
    let bad_type = manifest(
        "1.21.1",
        "[[feature]]\nkind = \"item\"\nid = \"ruby\"\n[feature.props]\nrarity = \"legendary\"\n",
    );
    assert!(err(&bad_type).contains("rarity"));
}

#[test]
fn bad_ids_refused() {
    for id in ["Ruby", "1ruby", "ruby-gem", ""] {
        let m = manifest(
            "1.21.1",
            &format!("[[feature]]\nkind = \"item\"\nid = \"{id}\"\n"),
        );
        assert!(validate(&m).is_err(), "accepted {id:?}");
    }
}

#[test]
fn dangling_reference_refused() {
    let recipe = "[[feature]]\nkind = \"recipe\"\nid = \"ruby_from_dirt\"\n[feature.props]\nkind = \"shapeless\"\ningredients = [\"minecraft:dirt\"]\nresult = \"demo_widget:ruby\"\n";
    assert!(err(&manifest("1.21.1", recipe)).contains("demo_widget:ruby"));
    let with_item = format!("[[feature]]\nkind = \"item\"\nid = \"ruby\"\n{recipe}");
    validate(&manifest("1.21.1", &with_item)).unwrap();
    let bad_vanilla = recipe.replace("minecraft:dirt", "minecraft:Dirt!");
    assert!(validate(&manifest(
        "1.21.1",
        &format!("[[feature]]\nkind = \"item\"\nid = \"ruby\"\n{bad_vanilla}")
    ))
    .is_err());
}

#[test]
fn shaped_recipe_pattern_and_keys_must_agree() {
    let item = "[[feature]]\nkind = \"item\"\nid = \"ruby\"\n";
    let shaped = |pattern: &str, keys: &str| {
        manifest("1.21.1", &format!("{item}[[feature]]\nkind = \"recipe\"\nid = \"r\"\n[feature.props]\nkind = \"shaped\"\npattern = {pattern}\nresult = \"ruby\"\n[feature.props.keys]\n{keys}\n"))
    };
    validate(&shaped("[\"XX\", \"XX\"]", "X = \"minecraft:dirt\"")).unwrap();
    assert!(
        validate(&shaped("[\"XY\"]", "X = \"minecraft:dirt\"")).is_err(),
        "Y has no key"
    );
    assert!(
        validate(&shaped(
            "[\"X\"]",
            "X = \"minecraft:dirt\"\nZ = \"minecraft:dirt\""
        ))
        .is_err(),
        "Z unused"
    );
    assert!(
        validate(&shaped("[\"XXXX\"]", "X = \"minecraft:dirt\"")).is_err(),
        "row too long"
    );
    assert!(
        validate(&shaped("[\"XX\", \"X\"]", "X = \"minecraft:dirt\"")).is_err(),
        "ragged rows"
    );
}

#[test]
fn duplicate_id_refused() {
    let m = manifest("1.21.1", "[[feature]]\nkind = \"item\"\nid = \"ruby\"\n[[feature]]\nkind = \"item\"\nid = \"ruby\"\n");
    assert!(err(&m).contains("ruby"));
}

#[test]
fn escaping_keeps_text_as_text() {
    let hostile = "a\"b\\c\nd{{x}}é";
    assert_eq!(java_string(hostile), "\"a\\\"b\\\\c\\nd{{x}}\\u00e9\"");
    let json: String = serde_json::from_str(&json_string(hostile)).unwrap();
    assert_eq!(json, hostile);
}

#[test]
fn explicit_tab_list_is_a_dependant_live_list_is_not() {
    let base = "[[feature]]\nkind = \"item\"\nid = \"ruby\"\n";
    let live = manifest(
        "1.21.1",
        &format!("{base}[[feature]]\nkind = \"creative_tab\"\nid = \"gems\"\n"),
    );
    validate(&live).unwrap();
    assert!(dependants(&live, FeatureKind::Item, "ruby").is_empty());
    let fixed = manifest("1.21.1", &format!("{base}[[feature]]\nkind = \"creative_tab\"\nid = \"gems\"\n[feature.props]\nitems = [\"ruby\"]\n"));
    validate(&fixed).unwrap();
    assert_eq!(
        dependants(&fixed, FeatureKind::Item, "ruby"),
        ["creative_tab gems"]
    );
}

#[test]
fn missing_manifest_is_not_a_feature_mod() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        ModManifest::load(dir.path()),
        Err(FeatureError::NotAFeatureMod(_))
    ));
}

#[test]
fn manifest_round_trips() {
    let m = manifest(
        "1.21.1",
        "[[feature]]\nkind = \"command\"\nid = \"hello\"\n[feature.props]\nreply = \"Hi\"\n",
    );
    let back: ModManifest = toml::from_str(&m.to_toml()).unwrap();
    assert_eq!(back, m);
}

#[test]
fn block_and_item_share_id_refused() {
    let m = manifest("1.21.1", "[[feature]]\nkind = \"block\"\nid = \"ruby\"\n[[feature]]\nkind = \"item\"\nid = \"ruby\"\n");
    assert!(err(&m).contains("ruby"));
}

#[test]
fn tab_refs_must_be_this_mod() {
    let base = "[[feature]]\nkind = \"item\"\nid = \"ruby\"\n[[feature]]\nkind = \"creative_tab\"\nid = \"gems\"\n[feature.props]\n";
    assert!(err(&manifest(
        "1.21.1",
        &format!("{base}icon = \"minecraft:dirt\"\n")
    ))
    .contains("icon"));
    assert!(err(&manifest(
        "1.21.1",
        &format!("{base}items = [\"minecraft:dirt\"]\n")
    ))
    .contains("items"));
    validate(&manifest("1.21.1", &format!("{base}icon = \"ruby\"\n"))).unwrap();
}

#[test]
fn hostile_project_fields_refused() {
    let good = manifest("1.21.1", "");
    validate(&good).unwrap();
    let mut m = good.clone();
    m.package = "demo.x; public class Evil { static {} } class Y".into();
    assert!(err(&m).contains("package"));
    let mut m = good.clone();
    m.main_class = "A{static{}}class B".into();
    assert!(err(&m).contains("main_class"));
    let mut m = good.clone();
    m.mod_id = "demo\"widget".into();
    assert!(err(&m).contains("mod_id"));
    let mut m = good.clone();
    m.package = "demo.class".into();
    assert!(err(&m).contains("package"), "Java keyword");
    let mut m = good;
    m.name = "  ".into();
    assert!(err(&m).contains("name"));
}

#[test]
fn control_characters_never_become_unicode_escapes() {
    // Java decodes \uXXXX before parsing, so \u000d would end the string literal.
    let s = java_string("a\rb\tc\u{0}d\u{1f}e\u{2028}");
    assert!(
        !s.to_ascii_lowercase().contains("\\u000") && !s.contains("\\u001"),
        "{s}"
    );
    assert_eq!(s, "\"a\\rb\\tc\\000d\\037e\\u2028\"");
}

#[test]
fn windows_generated_keys_are_normalised_on_load() {
    let dir = tempfile::tempdir().unwrap();
    let text = format!("{HEAD}\n[generated]\n'src\\main\\java\\A.java' = \"00\"\n");
    std::fs::write(dir.path().join("ummp-mod.toml"), text).unwrap();
    let m = ModManifest::load(dir.path()).unwrap();
    assert_eq!(
        m.generated.keys().collect::<Vec<_>>(),
        ["src/main/java/A.java"]
    );
}

#[test]
fn wrong_type_messages_name_the_type() {
    let m = manifest(
        "1.21.1",
        "[[feature]]\nkind = \"item\"\nid = \"ruby\"\n[feature.props]\ncolor = 5\n",
    );
    let e = err(&m);
    assert!(e.contains("color") && e.contains("integer"), "{e}");
    let m = manifest(
        "1.21.1",
        "[[feature]]\nkind = \"item\"\nid = \"ruby\"\n[feature.props]\nrarity = true\n",
    );
    let e = err(&m);
    assert!(e.contains("rarity") && e.contains("boolean"), "{e}");
}
