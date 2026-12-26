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
        bool rising = y > last + .01f, falling = y < last - .01f;
        float left = 0, right = 0, drop = 0;
        // Standing still: plant each foot on its own ground height (slopes and steps).
        if (speed < .1f && !rising && !falling) {
            left = FootHeight(body, root, -1);
            right = FootHeight(body, root, 1);
            drop = std::min(std::max(-std::min(left, right), 0.f), .5f);
        }
        Pose(body, std::sin(phase) * std::min(speed / 20, .7f),
             rising    ? -1.3f
             : falling ? -.7f
                       : 0.f,
             drop, LegBend(left + drop), LegBend(right + drop));
        last = y;
    });
}
