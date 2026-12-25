#include <Purna.hpp>
#include <cstdio>

static Instance hud, player;
static Instance find_player() {
    Instance body = purna::workspace().FindFirstChild("Player");
    if (!body) return body;
    Instance root = body.FindFirstChild("HumanoidRootPart");
    return root ? root : body;
}
static Instance find_hud() {
    return purna::game().GetService("StarterGui").FindFirstChild("HUD");
}
static float distance(Instance a, Instance b) {
    Vector3 pa = a["Position"], pb = b["Position"];
    return (pa - pb).Magnitude();
}

static Instance beacons[4];
static int stage = 0;
static float elapsed = 0;

void Start() {
    hud = find_hud();
    player = find_player();
    for (int i = 0; i < 4; ++i)
        beacons[i] = purna::workspace().FindFirstChild("Beacon" + std::to_string(i + 1));
}

void Update(float dt) {
    if (!player || stage >= 4) return;
    elapsed += dt;
    Instance beacon = beacons[stage];
    if (distance(beacon, player) < 2.5f) {
        beacon["Visible"] = false;
        if (++stage < 4) beacons[stage]["Color"] = Color3::FromRGB(255, 184, 20);
    }
    char text[96];
    if (stage >= 4) std::snprintf(text, sizeof text, "Relay complete! %.2f s", elapsed);
    else std::snprintf(text, sizeof text, "Gold beacon  %d / 4   %.1f s", stage + 1, elapsed);
    hud["Text"] = text;
}
