"""Check that every JSONPath of the template exists in sample_status.json. Run: python3 -I check_paths.py"""
import json, re, pathlib, yaml
here = pathlib.Path(__file__).parent
data = json.loads((here / "sample_status.json").read_text())
tpl = yaml.safe_load((here / "template_notturni.yaml").read_text())["zabbix_export"]["templates"][0]
def walk(path, obj, root=None):
    root = root or obj
    for part in re.findall(r"\.([A-Za-z_0-9]+)|\['([^']+)'\]", path):
        key = part[0] or part[1]
        if key == "{#COMP}":
            return all(walk(path.replace("{#COMP}", c), root, root) for c in root["components"])
        if not isinstance(obj, dict) or key not in obj:
            return False
        obj = obj[key]
    return True
paths = [s["parameters"][0] for it in tpl["items"] + tpl["discovery_rules"][0]["item_prototypes"]
         for s in it.get("preprocessing", []) if s["type"] == "JSONPATH"]
bad = [p for p in paths if not walk(p, data)]
print(f"{len(paths)} JSON paths checked, {len(bad)} missing", bad)
raise SystemExit(1 if bad else 0)
