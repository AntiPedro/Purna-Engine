#include <Purna.hpp>
#include "StarterPlayer.StarterPlayerScripts.Avatar"
#include <algorithm>

// Ground height under each foot, relative to the sole of a character standing on flat ground.
static float FootHeight(Instance body, Instance root, float x) {
    CFrame frame = root.Get<CFrame>("CFrame");
    Vector3 foot = frame * Vector3(x * .38f, 0, -.12f);
    purna::RaycastParams params;
    params.AddToFilter(body);
    auto hit = purna::workspace().Call("Raycast", {foot, Vector3(0, -3.5f, 0), params});
    if (hit.IsNil()) return 0;
    float sole = foot.y - root.Get<Vector3>("Size").y * .5f;
    return hit.As<Instance>().Get<Vector3>("Position").y - sole;
}
// Leg bend (radians) that shortens a two-segment leg of length 1.33 by `rise`.
static float LegBend(float rise) {
    return std::acos(1 - std::min(std::max(rise, 0.f), .7f) / 1.33f);
}

// An edited Avatar module may still define the three-argument Pose.
template <class... Legs>
static void Apply(Instance body, float swing, float lift, Legs... legs) {
    if constexpr (requires { Pose(body, swing, lift, legs...); })
        Pose(body, swing, lift, legs...);
    else
        Pose(body, swing, lift);
}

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
        Apply(body, std::sin(phase) * std::min(speed / 20, .7f),
             rising    ? -1.3f
             : falling ? -.7f
                       : 0.f,
             drop, LegBend(left + drop), LegBend(right + drop));
        last = y;
    });
}
