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

static Instance laser, finish;
static Vector3 origin;
static float elapsed = 0;
static bool won = false;

void Start() {
    hud = find_hud();
    player = find_player();
    laser = purna::workspace().FindFirstChild("Laser");
    finish = purna::workspace().FindFirstChild("Finish");
    if (player) origin = player["Position"];
}

void Update(float dt) {
    if (!player || won) return;
    elapsed += dt;
    Vector3 beam(7 * std::sin(2 * elapsed), 1, -13);
    laser["Position"] = beam;
    Vector3 p = player["Position"];
    hud["Text"] = "Dodge the red beam and reach green";
    if (std::fabs(p.x - beam.x) < 7 && std::fabs(p.z - beam.z) < 1.6f && p.y < 4) {
        player["Position"] = origin;
        hud["Text"] = "Hit! Try again";
    } else if (distance(player, finish) < 2.5f) {
        won = true;
        char text[64];
        std::snprintf(text, sizeof text, "Safe! %.2f s", elapsed);
        hud["Text"] = text;
    }
}
