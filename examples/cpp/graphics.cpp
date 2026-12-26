// Switches every graphics option from C++. Keys 1-5 toggle shadows, ambient occlusion, fog,
// reflections and indirect light. Use as a LocalScript in StarterPlayerScripts.
#include <Purna.hpp>

static purna::Graphics graphics;

void Start() {
    graphics.shadows = 1;
    graphics.ambientOcclusion = true;
    graphics.indirectLighting = true;
    purna::SetGraphics(graphics);
}

void Update(float) {
    static bool held[5] = {};
    static const char* keys[5] = {"1", "2", "3", "4", "5"};
    auto input = purna::game().GetService("UserInputService");
    for (int i = 0; i < 5; ++i) {
        bool down = input.Call("IsKeyDown", {keys[i]}).As<bool>();
        if (down && !held[i]) {
            if (i == 0) graphics.shadows = (graphics.shadows + 1) % 3;
            if (i == 1) graphics.ambientOcclusion = !graphics.ambientOcclusion;
            if (i == 2) graphics.fog = !graphics.fog;
            if (i == 3) graphics.reflections = !graphics.reflections;
            if (i == 4) graphics.indirectLighting = !graphics.indirectLighting;
            purna::SetGraphics(graphics);
        }
        held[i] = down;
    }
}
