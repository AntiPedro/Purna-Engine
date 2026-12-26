#include <Purna.hpp>
#include "StarterPlayer.StarterPlayerScripts.Avatar"

void Start() {
    auto body = purna::script().Get<Instance>("Parent");
    auto root = body.FindFirstChild("HumanoidRootPart");
    auto h = body.FindFirstChild("Humanoid");
    Pose(body, 0, 0);
    static float last = root.Get<Vector3>("Position").y, phase = 0;
    purna::game().GetService("RunService").Connect("RenderStepped", [=](double dt) {
        float y = root.Get<Vector3>("Position").y;
        // Physics owns the limbs while the character is a ragdoll.
        if (h.Get<bool>("Ragdoll")) {
            last = y;
            return;
        }
        float speed = h.Get<Vector3>("MoveDirection").Magnitude() * h.Get<float>("WalkSpeed");
        phase += dt * speed * .75f;
        Pose(body, std::sin(phase) * std::min(speed / 20, .7f),
             y > last + .01f   ? -1.3f
             : y < last - .01f ? -.7f
                               : 0.f);
        last = y;
    });
}
