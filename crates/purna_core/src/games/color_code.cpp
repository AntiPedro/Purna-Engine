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

static Instance pads[3];
static const int order[4] = {2, 1, 3, 1};
static int last = 0, step = 0;

void Start() {
    hud = find_hud();
    player = find_player();
    for (int i = 0; i < 3; ++i)
        pads[i] = purna::workspace().FindFirstChild("Pad" + std::to_string(i + 1));
}

void Update(float) {
    if (!player || step >= 4) return;
    int pad = 0;
    for (int i = 0; i < 3; ++i)
        if (distance(player, pads[i]) < 2.6f) pad = i + 1;
    if (pad != 0 && pad != last) step = order[step] == pad ? step + 1 : 0;
    last = pad;
    char text[96];
    std::snprintf(text, sizeof text, "Gold - Blue - Green - Blue  |  %d / 4", step);
    hud["Text"] = step == 4 ? "Code accepted!" : text;
}
