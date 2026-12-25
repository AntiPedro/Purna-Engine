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

static Instance key, door, goal;

void Start() {
    hud = find_hud();
    player = find_player();
    key = purna::workspace().FindFirstChild("Key");
    door = purna::workspace().FindFirstChild("Door");
    goal = purna::workspace().FindFirstChild("Goal");
    hud["Text"] = "Find the golden key";
}

void Update(float dt) {
    if (!player) return;
    if (key["Visible"].As<bool>() && distance(key, player) < 2.5f) {
        key["Visible"] = false;
        door["CanCollide"] = false;
        hud["Text"] = "Gate open! Reach the green orb";
    }
    if (!key["Visible"].As<bool>()) {
        Vector3 d = door["Position"];
        if (d.y < 11) door["Position"] = d + Vector3(0, dt * 6, 0);
        if (distance(player, goal) < 2.5f) {
            hud["Text"] = "Puzzle solved!";
            goal["Visible"] = false;
        }
    }
}
