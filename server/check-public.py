"""Check the Rust public-route contract against the committed research record."""
import json
from pathlib import Path
import sys
from urllib.error import HTTPError
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parent.parent
SCHEMA = "/schemas/experiment-result.v1.schema.json"


def fetch(origin, path, mime):
    with urlopen(origin + path, timeout=8) as response:
        assert response.status == 200, path
        assert response.geturl() == origin + path, f"unexpected redirect: {path}"
        assert response.headers.get_content_type() == mime, path
        return response.read()


def main():
    origin = sys.argv[1].rstrip("/")
    register = json.loads((ROOT / "site/src/data/experiment-register.json").read_text())
    pages = {"/": "Living Laboratory", "/experiments": "Run experiment",
             "/charter": "How we work", "/demo": "Two-browser demo", "/results": "Index (JSON)"}
    pages.update(("/experiments/" + item["id"].lower(), item["id"]) for item in register)
    for path, marker in pages.items():
        assert marker in fetch(origin, path, "text/html").decode(), path

    expected = sorted("/" + file.relative_to(ROOT).as_posix()
                      for file in (ROOT / "results").rglob("*.json"))
    assert expected, "no committed research results found"
    index = json.loads(fetch(origin, "/results/index.json", "application/json"))
    assert index == {"schema": SCHEMA, "results": expected}, index
    for path in [SCHEMA, *expected]:
        raw = fetch(origin, path, "application/json")
        assert raw == (ROOT / path.lstrip("/")).read_bytes(), path
        result = json.loads(raw)
        if path != SCHEMA:
            page = fetch(origin, "/experiments/" + result["experiment"].lower(), "text/html")
            anchor = f'id="{result["run_id"]}"'.encode()
            assert anchor in page, path
    for path in ["/experiments/not-a-real-experiment", "/results/not-a-real-result.json"]:
        try:
            fetch(origin, path, "text/html")
        except HTTPError as exc:
            assert exc.code == 404, path
        else:
            raise AssertionError(f"unexpected success for {path}")
    print(f"Verified {len(pages)} HTML routes, schema and {len(expected)} unchanged results")


if __name__ == "__main__":
    main()
