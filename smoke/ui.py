#!/usr/bin/python3
"""ui.py <seconds> <name> [rect | value] | --all: where the middle of this control of the editor is, as somebody's screen reader is told it. --all lists every name."""
import sys, time, gi, gi.repository.GLib
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi
Atspi.init()
def all_of(node, deep=0):
    if node is None or deep > 40: return
    yield node
    try: count = node.get_child_count()
    except Exception: return
    for i in range(count):
        try: child = node.get_child_at_index(i)
        except Exception: continue
        yield from all_of(child, deep + 1)
end = time.time() + float(sys.argv[1]); want = sys.argv[2]
while True:
  # What is asked for may be gone a moment later: then it is asked again.
  try:
    desk = Atspi.get_desktop(0)
    nodes = [n for i in range(desk.get_child_count()) for n in all_of(desk.get_child_at_index(i))]
    if want == "--all" and len(nodes) > 5:
        print("\n".join([" ".join([n.get_role_name(), "|", n.get_name() or "", "| checked" if n.get_state_set().contains(Atspi.StateType.CHECKED) or n.get_state_set().contains(Atspi.StateType.PRESSED) else ""]) for n in nodes]))
        break
    if want == "--rects":
        apps = [desk.get_child_at_index(i) for i in range(desk.get_child_count())]
        nodes = [n for a in apps if a is not None and a.get_name() != "xfwm4" for n in all_of(a)]
    if want == "--rects" and len(nodes) > 8:
        for n in nodes:
            try: r = n.get_extents(Atspi.CoordType.SCREEN)
            except gi.repository.GLib.GError: continue
            print(" ".join((n.get_name() or "").split()), r.x, r.y, r.width, r.height, sep="\t")
        break
    hit = next((n for n in nodes if (n.get_name() or "") == want), None)
    if hit:
        if sys.argv[3:] == ["value"]: print(Atspi.Value.get_current_value(hit)); break
        r = hit.get_extents(Atspi.CoordType.SCREEN); print(*([r.x, r.y, r.width, r.height] if sys.argv[3:] == ["rect"] else [r.x + r.width // 2, r.y + r.height // 2])); break
  except gi.repository.GLib.GError as why: nodes = []
  if time.time() > end: sys.exit(f"nothing is called {want!r}: " + ", ".join(sorted({n.get_name() or "" for n in nodes})))
  time.sleep(0.5)
