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

static float elapsed = 0;
static bool won = false;

void Start() {
    hud = find_hud();
    player = find_player();
}

void Update(float dt) {
    if (!player || won) return;
    elapsed += dt;
    char text[96];
    std::snprintf(text, sizeof text, "Reach the green platform  |  %.1f s", elapsed);
    Vector3 p = player["Position"];
    if (std::fabs(p.z + 60) < 2.8f && std::fabs(p.x) < 2.8f && std::fabs(p.y - 12.5f) < 0.05f) {
        won = true;
        std::snprintf(text, sizeof text, "Finish!  %.2f s", elapsed);
        purna::Print(text);
    }
    hud["Text"] = text;
}
