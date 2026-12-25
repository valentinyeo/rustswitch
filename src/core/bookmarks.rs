use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub name: String,
    pub url: String,
}

pub fn parse_edge_bookmarks_json(raw: &str) -> Vec<Bookmark> {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_nodes(&val, &mut out);
    out
}

fn collect_nodes(node: &Value, out: &mut Vec<Bookmark>) {
    match node {
        Value::Object(map) => {
            if map.get("type").and_then(Value::as_str) == Some("url") {
                if let (Some(name), Some(url)) = (
                    map.get("name").and_then(Value::as_str),
                    map.get("url").and_then(Value::as_str),
                ) {
                    if !url.is_empty() {
                        out.push(Bookmark {
                            name: name.to_string(),
                            url: url.to_string(),
                        });
                    }
                }
            }
            for child in map.values() {
                collect_nodes(child, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_nodes(item, out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_chromium_edge_bookmarks_tree() {
        let json = r#"{
          "roots": {
            "bookmark_bar": {
              "type": "folder",
              "children": [
                { "type": "url", "name": "Rust Docs", "url": "https://doc.rust-lang.org" },
                {
                  "type": "folder",
                  "name": "Nested",
                  "children": [
                    { "type": "url", "name": "Café Guide", "url": "https://example.com/cafe" }
                  ]
                }
              ]
            }
          }
        }"#;
        let items = parse_edge_bookmarks_json(json);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "Rust Docs");
        assert_eq!(items[1].name, "Café Guide");
    }
}
