//! Finding the files that a message can name: in the folder where it works, and only for Flab's page.

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, id, wait_until};

fn names(found: &Value) -> Vec<&str> {
    let files = found["files"].as_array().unwrap();
    files.iter().map(|file| file.as_str().unwrap()).collect()
}

#[test]
fn files_are_found_where_the_message_goes() {
    let bench = Bench::talking(&json!([[{"say": "one"}]]));
    bench.write("shop/total-of-a-product.txt", "");
    bench.write("flab/total-of-flab.txt", "");
    let server = bench.serve();

    // For a new conversation it is the folder of the product.
    let found = server.get("/api/files?text=total-of&product=shop");
    assert_eq!(names(&found), ["total-of-a-product.txt"], "{found}");
    let found = server.get("/api/files?text=total-of");
    assert_eq!(names(&found), ["total-of-flab.txt"], "{found}");

    // And then the one that it works in, which is a copy without what wasn't committed.
    let new = json!({"text": "Look", "key": "a", "product": "shop", "place": {"type": "copy"}});
    let own = id(&server.post("/api/conversations", &new));
    wait_until("the copy", || {
        server.get(&format!("/api/conversations/{own}"))["state"] == "ready"
    });
    let found = server.get(&format!("/api/files?text=total-of&conversation={own}"));
    assert_eq!(names(&found), Vec::<&str>::new(), "{found}");

    let path = format!("/api/files?text=&product=shop&conversation={own}");
    let (status, answer) = server.request("GET", &path, None);
    assert_eq!(status, 400, "{answer}");
    let (status, answer) = server.request("GET", "/api/files?text=&conversation=none", None);
    assert_eq!(status, 404, "{answer}");
}

#[test]
fn a_tool_finds_no_files() {
    let bench = Bench::talking(&json!([]));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let path = "/api/files?text=&product=shop";
    assert_eq!(page.get(path, None).0, 200);
    let (status, answer) = page.get(path, Some("board"));
    assert_eq!(status, 403, "{answer}");
}
