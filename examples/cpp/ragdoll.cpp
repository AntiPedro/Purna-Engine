// Press R to knock your character over and R again to stand up. Also builds a door on a
// limited hinge. Use as a LocalScript in StarterPlayerScripts.
#include <Purna.hpp>

void Start() {
    auto ws = purna::workspace();

    auto post = Instance::New("Part", ws);
    post.Set("Name", "Post");
    post.Set("Anchored", true);
    post.Set("Position", Vector3(10, 3, 0));
    post.Set("Size", Vector3(1, 6, 1));
    auto door = Instance::New("Part", ws);
    door.Set("Name", "Door");
    door.Set("Position", Vector3(13, 3, 0));
    door.Set("Size", Vector3(4, 5, 0.4f));
    auto frame = Instance::New("Attachment", post);
    frame.Set("Name", "Frame");
    auto side = Instance::New("Attachment", door);
    side.Set("Name", "Side");
    side.Set("Position", Vector3(-3, 0, 0));

    auto hinge = Instance::New("HingeConstraint", post);
    hinge.Set("Name", "DoorHinge");
    hinge.Set("Attachment0", "Workspace.Post.Frame");
    hinge.Set("Attachment1", "Workspace.Door.Side");
    hinge.Set("Axis", Vector3(0, 1, 0));
    hinge.Set("LimitsEnabled", true);
    hinge.Set("LowerAngle", -90.0f);
    hinge.Set("UpperAngle", 90.0f);
    hinge.Set("CollideConnected", false);

}

void Update(float) {
    static bool held = false;
    auto input = purna::game().GetService("UserInputService");
    bool down = input.Call("IsKeyDown", {"R"}).As<bool>();
    auto body = purna::workspace().FindFirstChild("Player");
    if (down && !held && body) {
        auto humanoid = body.FindFirstChild("Humanoid");
        humanoid.Set("Ragdoll", !humanoid.Get<bool>("Ragdoll"));
    }
    held = down;
}
