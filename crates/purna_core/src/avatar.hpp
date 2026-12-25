#include <Purna.hpp>
// C++ character pose, relative to each joint's parent.
inline void Pose(Instance body, float swing, float lift) {
    auto joint = [&](std::string name, std::string parent, Vector3 offset, float angle = 0) {
        auto part = body.FindFirstChild(name);
        auto base = body.FindFirstChild(parent);
        if (part && base)
            part["CFrame"] =
                base.Get<CFrame>("CFrame") * CFrame(offset) * CFrame::Angles(angle, 0, 0);
    };
    joint("LowerTorso", "HumanoidRootPart", {0, -.12f, 0});
    joint("UpperTorso", "LowerTorso", {0, .69f, 0});
    joint("Head", "UpperTorso", {0, .95f, 0});
    for (float x : {-1.f, 1.f}) {
        std::string side = x < 0 ? "Left" : "Right";
        auto arm = side + "UpperArm", leg = side + "UpperLeg";
        joint(arm, "UpperTorso", {x, .1f, 0}, lift - x * swing);
        joint(side + "LowerArm", arm, {0, -.6f, 0});
        joint(side + "Hand", side + "LowerArm", {0, -.42f, 0});
        joint(leg, "LowerTorso", {x * .38f, -.62f, 0}, x * swing);
        joint(side + "LowerLeg", leg, {0, -.68f, 0});
        joint(side + "Foot", side + "LowerLeg", {0, -.44f, -.12f});
    }
}
