// Coin Run HUD: shows the replicated state and asks the server for a restart.
#include <Purna.hpp>
#include <string>

static Instance counter, panel, message;

static Instance make(const char* cls, const char* name, Instance parent, UDim2 position,
                     UDim2 size) {
    Instance gui = Instance::New(cls, parent);
    gui["Name"] = name;
    gui["Position"] = position;
    gui["Size"] = size;
    gui["BackgroundColor3"] = Color3::FromRGB(28, 34, 52);
    return gui;
}

static void style_text(Instance label, const char* text, int size) {
    label["Text"] = text;
    label["TextSize"] = size;
    label["TextColor3"] = Color3(1, 1, 1);
}

void Start() {
    Instance screen = Instance::New("ScreenGui", purna::game().GetService("StarterGui"));
    screen["Name"] = "CoinRunHud";

    counter = make("TextLabel", "Counter", screen, UDim2::fromOffset(16, 16),
                   UDim2::fromOffset(280, 40));
    style_text(counter, "", 20);

    panel = make("Frame", "Panel", screen, UDim2::fromScale(0.5f, 0.5f),
                 UDim2::fromOffset(320, 160));
    panel["AnchorPoint"] = Vector2(0.5f, 0.5f);
    panel["Visible"] = false;

    message = make("TextLabel", "Message", panel, UDim2::fromOffset(10, 10),
                   UDim2::fromOffset(300, 60));
    style_text(message, "", 28);

    Instance again = make("TextButton", "PlayAgain", panel, UDim2::fromOffset(60, 90),
                          UDim2::fromOffset(200, 48));
    again["BackgroundColor3"] = Color3::FromRGB(40, 150, 90);
    style_text(again, "Play again", 22);
    again.Connect("Activated", [] {
        Instance remote =
            purna::game().GetService("ReplicatedStorage").FindFirstChild("Restart");
        if (remote) remote.Call("FireServer");
    });
}

void Update(float) {
    Instance state = purna::game().GetService("ReplicatedStorage").FindFirstChild("State");
    if (!state) return;
    const std::string status = state.FindFirstChild("Status").Get<std::string>("Value");
    const int score = state.FindFirstChild("Score").Get<int>("Value");
    const int lives = state.FindFirstChild("Lives").Get<int>("Value");
    counter["Text"] = "Coins " + std::to_string(score) + " / 5    Lives " + std::to_string(lives);
    panel["Visible"] = status != "playing";
    message["Text"] = status == "won" ? "You win!" : "Caught!";
}
