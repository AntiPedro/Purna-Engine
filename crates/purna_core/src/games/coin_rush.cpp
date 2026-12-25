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

static Instance coins[5];
static int score = 0;
static float time_left = 20;

void Start() {
    hud = find_hud();
    player = find_player();
    for (int i = 0; i < 5; ++i)
        coins[i] = purna::workspace().FindFirstChild("Coin" + std::to_string(i + 1));
}

void Update(float dt) {
    if (!player || time_left <= 0 || score == 5) return;
    time_left -= dt;
    for (Instance coin : coins) {
        if (coin["Visible"].As<bool>() && distance(coin, player) < 2.1f) {
            coin["Visible"] = false;
            ++score;
            purna::Print("Coin " + std::to_string(score));
        }
    }
    char text[96];
    std::snprintf(text, sizeof text, "Coins  %d / 5    |    %.1f s", score, time_left);
    if (score == 5) hud["Text"] = "All coins collected!";
    else if (time_left <= 0) hud["Text"] = "Time up! Stop and Play to retry.";
    else hud["Text"] = text;
}
