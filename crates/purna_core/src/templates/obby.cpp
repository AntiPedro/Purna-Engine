// Obby: yeşil platforma zıplayarak ulaş. Aşağıdaki lava seni başa döndürür.
#include <Purna.hpp>
#include <string>

static const Vector3 SPAWN(0, 4, 2);
static float seconds = 0;
static bool finished = false;

static Instance player_root() {
    Instance body = purna::workspace().FindFirstChild("Player");
    return body ? body.FindFirstChild("HumanoidRootPart") : body;
}

static Instance message() {
    Instance hud = purna::game().GetService("StarterGui").FindFirstChild("HUD");
    return hud ? hud.FindFirstChild("Message") : hud;
}

static void send_home(Instance root) {
    root["Position"] = SPAWN;
    root["AssemblyLinearVelocity"] = Vector3();
}

void Start() {
    Instance world = purna::workspace();
    world.FindFirstChild("Lava").Connect("Touched", [](Instance other) {
        if (other && other.Name() == "HumanoidRootPart") send_home(other);
    });
    world.FindFirstChild("Finish").Connect("Touched", [](Instance other) {
        if (finished || !other || other.Name() != "HumanoidRootPart") return;
        finished = true;
        Instance label = message();
        if (label) label["Text"] = "You win!";
        purna::Print("Finished in " + std::to_string(static_cast<int>(seconds)) + " s");
    });
}

void Update(float dt) {
    if (!finished) seconds += dt;
    Instance root = player_root();
    if (!root) return;
    Vector3 position = root["Position"];
    if (position.y < -12) send_home(root);
}
