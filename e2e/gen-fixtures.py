#!/usr/bin/env python3
"""Build e2e/fixtures.json from the DEMO payloads in app/ui/src (shapes the UI parsers accept,
same as the plugin REST routes return), then grow the lists so scrolling/search are testable.
Run: python3 e2e/gen-fixtures.py"""
import json, os, re
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

SRC = ROOT + "/app/ui/src/"
out = {}
for f in ["dashboard", "inbox", "manage", "posts", "shop", "shopmore"]:
    s = open(SRC + f + ".rs").read()
    for m in re.finditer(r"const (DEMO[A-Z_]*): &str = r(#+)\"(.*?)\"\2;", s, re.S):
        out[f + "." + m.group(1)] = json.loads(m.group(3))

posts = out["posts.DEMO"]["items"]
titles = ["Why does my drain smell?", "Blocked sink: five quick fixes", "Boiler service guide", "Leak under the bath",
          "Frozen pipe checklist", "New customer offer", "Gutter cleaning in autumn", "Toilet keeps running",
          "Choosing a plumber", "Pipe insulation tips", "Radiator bleeding steps", "Hot water cylinder basics",
          "Tap washer replacement", "Shower pressure low", "Drain rods explained", "Water meter reading",
          "Winter heating costs", "Emergency call-out hours", "Kitchen waste disposal", "Septic tank care",
          "Stopcock location", "Limescale removal", "Garden tap frost cover", "Dishwasher drain blocked"]
statuses = ["publish", "publish", "draft", "publish", "future"]
for i, t in enumerate(titles):
    posts.append({"id": 200 - i, "title": t, "status": statuses[i % 5], "date": "2026-11-%02d 10:00:00" % (28 - i % 27),
                  "excerpt": "Short summary of: " + t, "comment_count": i % 4, "can_edit": True})
prods = out["shop.DEMO_PRODUCTS"]["items"]
for i in range(20):
    prods.append({"id": 300 + i, "name": "Fitting %d (brass)" % (i + 1), "status": "publish", "sku": "FT-%d" % (i + 1),
                  "price": str(3 + i), "regular_price": str(3 + i), "sale_price": "", "manage_stock": True,
                  "stock": i % 7, "stock_status": "instock" if i % 7 else "outofstock", "image": ""})
orders = out["shop.DEMO_ORDERS"]["items"]
st = ["processing", "completed", "pending", "on-hold", "cancelled", "refunded"]
names = ["Ann Lee", "Sam Brown", "Mia Clark", "Joe Hall", "Eva Stone", "Tom Reed"]
for i in range(20):
    orders.append({"id": 90 - i, "number": str(90 - i), "status": st[i % 6], "total": "%d.00" % (10 + i * 3),
                   "currency": "GBP", "date": "2026-12-%02dT09:00:00" % (14 - i % 13), "customer": names[i % 6], "items": 1 + i % 3})
for k in ("posts.DEMO", "shop.DEMO_PRODUCTS", "shop.DEMO_ORDERS"):
    out[k]["total"] = len(out[k]["items"])
out["posts.DEMO"]["pages"] = 2
out["comments"] = out["inbox.DEMO_COMMENTS"]
out["messages"] = out["inbox.DEMO_MESSAGES"]
out["sites"] = out["manage.DEMO_SITES"]
json.dump(out, open(ROOT + "/e2e/fixtures.json", "w"), indent=1, ensure_ascii=False)
print("fixtures.json written:", {k: (len(v["items"]) if isinstance(v, dict) and isinstance(v.get("items"), list) else "-") for k, v in out.items()})
