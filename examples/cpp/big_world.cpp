// A large world kept cheap: a 40 x 40 field of pillars and spheres with regional loading and
// level of detail. Press G to compare with streaming off. Use as a Script in
// ServerScriptService.
#include <Purna.hpp>

static bool streaming = true;

void Start() {
    for (int x = -20; x < 20; ++x) {
        for (int z = -20; z < 20; ++z) {
            auto part = Instance::New("Part", purna::workspace());
            part["Anchored"] = true;
            part["Size"] = Vector3(4, 4, 4);
            part["Shape"] = (x + z) % 2 == 0 ? 1 : 2;  // Sphere : Cylinder
            part["Position"] = Vector3(x * 24.0f, 2, z * 24.0f);
        }
    }
    purna::SetStreaming(streaming, 200);
}

void Update(float) {
    static bool held = false;
    bool down = purna::game().GetService("UserInputService").Call("IsKeyDown", {"G"}).As<bool>();
    if (down && !held) {
        streaming = !streaming;
        purna::SetStreaming(streaming, 200);
    }
    held = down;
}
