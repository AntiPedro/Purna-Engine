// A guard that walks to a marker and jumps the low wall in between. Use as a Script in
// ServerScriptService; the walking itself is Humanoid:MoveTo.
#include <Purna.hpp>

static Instance Block(const char* name, Instance parent, Vector3 at, Vector3 size) {
    auto part = Instance::New("Part", parent);
    part.Set("Name", name);
    part.Set("Anchored", true);
    part.Set("Position", at);
    part.Set("Size", size);
    return part;
}

void Start() {
    auto ws = purna::workspace();
    Block("Floor", ws, Vector3(0, -1, 0), Vector3(80, 2, 80));
    Block("Wall", ws, Vector3(0, 1.5f, -10), Vector3(60, 3, 1));

    auto guard = Instance::New("Model", ws);
    guard.Set("Name", "Guard");
    Block("HumanoidRootPart", guard, Vector3(0, 2.05f, 0), Vector3(2, 4, 1));
    Block("Head", guard, Vector3(0, 4.6f, 0), Vector3(1, 1, 1));
    auto humanoid = Instance::New("Humanoid", guard);
    purna::MoveTo(humanoid, Vector3(0, 2, -20));
}
