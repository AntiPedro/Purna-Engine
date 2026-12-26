// An enemy that walks around walls towards a target: the player, or a part named "Target".
// It hears noises and sees the target directly. Use as a server Script.
#include <Purna.hpp>

static Instance enemy;
static std::vector<Vector3> path;
static float repath = 0;

void Start() {
    auto wall = Instance::New("Part", purna::workspace());
    wall.Set("Name", "Wall");
    wall.Set("Anchored", true);
    wall.Set("Position", Vector3(30, 3, 0));
    wall.Set("Size", Vector3(14, 6, 2));
    enemy = Instance::New("Part", purna::workspace());
    enemy.Set("Name", "Enemy");
    enemy.Set("Anchored", true);
    enemy.Set("Position", Vector3(30, 2, -12));
    enemy.Set("Size", Vector3(2, 4, 2));
    enemy.Set("Color", Color3(0.9f, 0.1f, 0.1f));
}

void Update(float dt) {
    auto target = purna::workspace().FindFirstChild("Target");
    if (!target) {
        auto body = purna::workspace().FindFirstChild("Player");
        if (body) target = body.FindFirstChild("HumanoidRootPart");
    }
    if (!target) return;
    repath -= dt;
    if (repath <= 0) {
        repath = 0.4f;
        path = purna::FindPath(enemy.Get<Vector3>("Position"), target.Get<Vector3>("Position"),
                               enemy);
    }
    purna::MoveAlong(enemy, path, 10, dt, 2);
}
