// Move East, West or Barrier in Studio and press Play to see a new route.
#include <Purna.hpp>

static bool east = true;
static float cooldown;
static std::vector<Vector3> route;
static unsigned nextPoint;

// MoveTo handles collision and step height. Replan if a leg stalls or a marker moves.
void Update(float dt) {
    cooldown -= dt;
    if (cooldown > 0) return;
    auto ws = purna::workspace();
    auto guard = ws.FindFirstChild("Guard");
    auto marker = ws.FindFirstChild(east ? "East" : "West");
    if (!guard || !marker) { cooldown = 1; return; }
    auto body = guard.FindFirstChild("HumanoidRootPart");
    auto h = guard.FindFirstChildOfClass("Humanoid");
    if (!body || !h) { cooldown = 1; return; }
    const auto here = body.Get<Vector3>("Position");
    const auto goal = marker.Get<Vector3>("Position");
    auto near = [](Vector3 a, Vector3 b) {
        a.y = b.y;
        return (a - b).Magnitude() < 0.45f;
    };
    if (near(here, goal)) {
        east = !east;
        route.clear();
        cooldown = 0.6f;
        return;
    }
    if (route.empty() || !near(route.back(), goal) ||
        (!purna::IsMoving(h) && nextPoint < route.size() && !near(here, route[nextPoint]))) {
        route = purna::FindPath(here, goal + Vector3(0, 1, 0), guard);
        nextPoint = 0;
    }
    while (nextPoint < route.size() && near(here, route[nextPoint])) ++nextPoint;
    if (nextPoint == route.size()) {
        route.clear();
        cooldown = 0.5f;
        return;
    }
    purna::MoveTo(h, route[nextPoint]);
    cooldown = 0.1f;
}
