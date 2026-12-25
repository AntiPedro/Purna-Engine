// Coin Run: collect five coins while a chaser hunts you. All game rules live here.
#include <Purna.hpp>
#include <string>

static constexpr int COINS = 5;
static constexpr int LIVES = 3;
static constexpr float ENEMY_SPEED = 6.f;
static const Vector3 COIN_SPOTS[COINS] = {
    {-14, 2, -10}, {14, 2, -10}, {-18, 2, 12}, {18, 2, 12}, {0, 2, 22}};
static const Vector3 ENEMY_HOME(0, 2, -34);

static Instance status, score, lives, enemy, coins[COINS], coinSound, hurtSound, winSound;
static bool taken[COINS];
static Vector3 spawnPoint(0, 3, 0);
static float grace = 0;

static Instance player_root() {
    Instance body = purna::workspace().FindFirstChild("Player");
    return body ? body.FindFirstChild("HumanoidRootPart") : body;
}

static Instance value(const char* cls, const char* name, Instance parent) {
    Instance v = Instance::New(cls, parent);
    v["Name"] = name;
    return v;
}

static Instance block(const std::string& name, Vector3 position, Vector3 size, Color3 color) {
    Instance part = Instance::New("Part", purna::workspace());
    part["Name"] = name;
    part["Size"] = size;
    part["Position"] = position;
    part["Color"] = color;
    part["Anchored"] = true;
    part["CanCollide"] = false;
    return part;
}

static Instance sound(const char* name, const char* file, double seconds) {
    Instance s = Instance::New("Sound", purna::workspace());
    s["Name"] = name;
    s["SoundId"] = file;
    s["TimeLength"] = seconds;
    return s;
}

static void send_home() {
    enemy["Position"] = ENEMY_HOME;
    Instance root = player_root();
    if (root) {
        root["Position"] = spawnPoint;
        root["AssemblyLinearVelocity"] = Vector3();
    }
    grace = 1.5f;
}

static void reset() {
    score["Value"] = 0;
    lives["Value"] = LIVES;
    status["Value"] = "playing";
    for (int i = 0; i < COINS; ++i) {
        taken[i] = false;
        coins[i]["Visible"] = true;
        coins[i]["CanTouch"] = true;
    }
    send_home();
}

static void collect(int i) {
    if (taken[i] || status.Get<std::string>("Value") != "playing") return;
    taken[i] = true;
    coins[i]["Visible"] = false;
    coins[i]["CanTouch"] = false;
    const int now = score.Get<int>("Value") + 1;
    score["Value"] = now;
    coinSound.Call("Play");
    if (now == COINS) {
        status["Value"] = "won";
        winSound.Call("Play");
    }
}

void Start() {
    Instance storage = purna::game().GetService("ReplicatedStorage");
    Instance state = value("Folder", "State", storage);
    status = value("StringValue", "Status", state);
    score = value("IntValue", "Score", state);
    lives = value("IntValue", "Lives", state);
    Instance restart = value("RemoteEvent", "Restart", storage);

    coinSound = sound("CoinSound", "coin.wav", 0.18);
    hurtSound = sound("HurtSound", "hurt.wav", 0.3);
    winSound = sound("WinSound", "win.wav", 0.5);

    for (int i = 0; i < COINS; ++i) {
        coins[i] = block("Coin" + std::to_string(i + 1), COIN_SPOTS[i], Vector3(1.5f, 1.5f, 0.4f),
                         Color3::FromRGB(255, 196, 40));
        coins[i].Connect("Touched", [i](Instance other) {
            if (other && other.Name() == "HumanoidRootPart") collect(i);
        });
    }
    enemy = block("Enemy", ENEMY_HOME, Vector3(2.5f, 3, 2.5f), Color3::FromRGB(220, 50, 60));
    Instance root = player_root();
    if (root) spawnPoint = root["Position"];

    restart.Connect("OnServerEvent", [] {
        if (status.Get<std::string>("Value") != "playing") reset();
    });
    reset();
}

void Update(float dt) {
    if (status.Get<std::string>("Value") != "playing") return;
    Instance root = player_root();
    if (!root) return;
    if (grace > 0) {
        grace -= dt;
        return;
    }
    Vector3 at = enemy["Position"];
    Vector3 target = root["Position"];
    Vector3 toward(target.x - at.x, 0, target.z - at.z);
    if (toward.Magnitude() > 2.2f) {
        enemy["Position"] = at + toward.Unit() * (ENEMY_SPEED * dt);
        return;
    }
    hurtSound.Call("Play");
    const int left = lives.Get<int>("Value") - 1;
    lives["Value"] = left;
    if (left <= 0)
        status["Value"] = "lost";
    else
        send_home();
}
