// Purna Engine C++ scripting API (MIT, independently authored).
//
// Scripts are ordinary C++20 compiled by wasi-sdk to WebAssembly (wasm32-wasi, reactor model,
// no exceptions) and run inside the engine. Define any of
//     void Start();            // once, when Play starts
//     void Update(float dt);   // every frame (RunService.Heartbeat cadence)
// and talk to the scene through Instance / Vector3 / Color3 / CFrame below.
#pragma once
#include <cmath>
#include <coroutine>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <functional>
#include <iostream>
#include <map>
#include <memory>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

namespace purna_abi {
// One marshalled value (56 bytes). Must match crates/purna_script/src/cpp.rs.
enum Tag : uint32_t { NIL = 0, BOOL, NUMBER, STRING, REF, VEC3, CFRAME, ARRAY, DICTIONARY };
struct Slot {
    uint32_t tag;
    uint32_t n;  // bool value, string length, ref handle or array length
    union {
        double num;
        uint32_t ptr;  // guest address of string bytes or array of Slot
        float f[12];
    };
};
#define PURNA_IMPORT(name) __attribute__((import_module("purna"), import_name(name)))
extern "C" {
PURNA_IMPORT("log") void p_log(int32_t level, const char* p, uint32_t len);
PURNA_IMPORT("get") void p_get(uint32_t h, const char* k, uint32_t kl, Slot* out);
PURNA_IMPORT("set") void p_set(uint32_t h, const char* k, uint32_t kl, const Slot* v);
PURNA_IMPORT("call")
void p_call(uint32_t h, const char* n, uint32_t nl, const Slot* args, uint32_t nargs, Slot* out);
PURNA_IMPORT("static_call")
void p_static_call(const char* ns, uint32_t nsl, const char* fn, uint32_t fnl, const Slot* args,
                   uint32_t nargs, Slot* out);
PURNA_IMPORT("global") void p_global(const char* n, uint32_t nl, Slot* out);
PURNA_IMPORT("connect") int32_t p_connect(uint32_t h, const char* e, uint32_t el, uint32_t cb);
PURNA_IMPORT("disconnect") void p_disconnect(int32_t conn);
}
}  // namespace purna_abi

struct Vector3 {
    float x = 0, y = 0, z = 0;
    Vector3() = default;
    Vector3(float x, float y, float z) : x(x), y(y), z(z) {}
    Vector3 operator+(Vector3 o) const { return {x + o.x, y + o.y, z + o.z}; }
    Vector3 operator-(Vector3 o) const { return {x - o.x, y - o.y, z - o.z}; }
    Vector3 operator-() const { return {-x, -y, -z}; }
    Vector3 operator*(float s) const { return {x * s, y * s, z * s}; }
    Vector3 operator/(float s) const { return {x / s, y / s, z / s}; }
    bool operator==(Vector3 o) const { return x == o.x && y == o.y && z == o.z; }
    float Dot(Vector3 o) const { return x * o.x + y * o.y + z * o.z; }
    Vector3 Cross(Vector3 o) const {
        return {y * o.z - z * o.y, z * o.x - x * o.z, x * o.y - y * o.x};
    }
    float Magnitude() const { return std::sqrt(Dot(*this)); }
    Vector3 Unit() const {
        float m = Magnitude();
        return m > 0 ? *this / m : Vector3();
    }
    Vector3 Lerp(Vector3 o, float t) const { return *this + (o - *this) * t; }
};
inline Vector3 operator*(float s, Vector3 v) { return v * s; }

struct Color3 {
    float r = 0, g = 0, b = 0;
    Color3() = default;
    Color3(float r, float g, float b) : r(r), g(g), b(b) {}
    static Color3 FromRGB(int r, int g, int b) { return {r / 255.f, g / 255.f, b / 255.f}; }
};

struct Vector2 {
    float x = 0, y = 0;
    Vector2() = default;
    Vector2(float x, float y) : x(x), y(y) {}
};

// A size or position along one axis: a fraction of the parent plus pixels.
struct UDim {
    float Scale = 0, Offset = 0;
    UDim() = default;
    UDim(float scale, float offset) : Scale(scale), Offset(offset) {}
};

struct UDim2 {
    UDim X, Y;
    UDim2() = default;
    UDim2(float xs, float xo, float ys, float yo) : X(xs, xo), Y(ys, yo) {}
    UDim2(UDim x, UDim y) : X(x), Y(y) {}
    static UDim2 fromScale(float x, float y) { return {x, 0, y, 0}; }
    static UDim2 fromOffset(float x, float y) { return {0, x, 0, y}; }
};

// Rotation is column-major (right, up, back); position is separate.
struct CFrame {
    Vector3 p;
    float m[9] = {1, 0, 0, 0, 1, 0, 0, 0, 1};
    CFrame() = default;
    CFrame(float x, float y, float z) : p(x, y, z) {}
    explicit CFrame(Vector3 v) : p(v) {}
    static CFrame Angles(float rx, float ry, float rz);
    Vector3 Position() const { return p; }
    CFrame Inverse() const {
        CFrame r;
        for (int i=0; i<3; ++i)
            for (int j=0; j<3; ++j) r.m[i*3+j] = m[j*3+i];
        r.p = r * (-p);
        return r;
    }
    Vector3 RightVector() const { return {m[0], m[1], m[2]}; }
    Vector3 UpVector() const { return {m[3], m[4], m[5]}; }
    Vector3 LookVector() const { return {-m[6], -m[7], -m[8]}; }
    Vector3 operator*(Vector3 v) const {
        return {p.x + m[0] * v.x + m[3] * v.y + m[6] * v.z,
                p.y + m[1] * v.x + m[4] * v.y + m[7] * v.z,
                p.z + m[2] * v.x + m[5] * v.y + m[8] * v.z};
    }
    CFrame operator*(const CFrame& o) const {
        CFrame r;
        r.p = *this * o.p;
        for (int c = 0; c < 3; ++c)
            for (int row = 0; row < 3; ++row)
                r.m[c * 3 + row] = m[row] * o.m[c * 3] + m[3 + row] * o.m[c * 3 + 1] +
                                   m[6 + row] * o.m[c * 3 + 2];
        return r;
    }
};

class Instance;
class Value {
public:
    purna_abi::Tag tag = purna_abi::NIL;
    bool b = false;
    double num = 0;
    std::string str;
    uint32_t handle = 0;
    float f[12] = {};
    std::vector<Value> items;

    mutable std::vector<purna_abi::Slot> encoded;
    Value(std::vector<Value> values) : tag(purna_abi::ARRAY), items(std::move(values)) {}
    static Value Dictionary(std::initializer_list<std::pair<std::string,Value>> fields) {
        Value v;
        v.tag = purna_abi::DICTIONARY;
        for (const auto& [key, value] : fields) {
            v.items.emplace_back(key);
            v.items.push_back(value);
        }
        return v;
    }
    Value() = default;
    Value(std::nullptr_t) {}
    Value(bool v) : tag(purna_abi::BOOL), b(v) {}
    Value(int v) : tag(purna_abi::NUMBER), num(v) {}
    Value(unsigned v) : tag(purna_abi::NUMBER), num(v) {}
    Value(float v) : tag(purna_abi::NUMBER), num(v) {}
    Value(double v) : tag(purna_abi::NUMBER), num(v) {}
    Value(const char* v) : tag(purna_abi::STRING), str(v) {}
    Value(std::string v) : tag(purna_abi::STRING), str(std::move(v)) {}
    Value(Vector3 v) : tag(purna_abi::VEC3) { f[0] = v.x, f[1] = v.y, f[2] = v.z; }
    Value(Color3 v) : tag(purna_abi::VEC3) { f[0] = v.r, f[1] = v.g, f[2] = v.b; }
    Value(Vector2 v) : tag(purna_abi::VEC3) { f[0] = v.x, f[1] = v.y, f[2] = 0; }
    Value(UDim v) : tag(purna_abi::ARRAY), items{Value(v.Scale), Value(v.Offset)} {}
    Value(const UDim2& v)
        : tag(purna_abi::ARRAY),
          items{Value(v.X.Scale), Value(v.X.Offset), Value(v.Y.Scale), Value(v.Y.Offset)} {}
    Value(const CFrame& c) : tag(purna_abi::CFRAME) {
        f[0] = c.p.x, f[1] = c.p.y, f[2] = c.p.z;
        for (int i = 0; i < 9; ++i) f[3 + i] = c.m[i];
    }
    inline Value(const Instance& i);

    bool IsNil() const { return tag == purna_abi::NIL; }
    template <class T> T As() const;

    void Encode(purna_abi::Slot& s) const {
        std::memset(&s, 0, sizeof s);
        s.tag = tag;
        switch (tag) {
            case purna_abi::BOOL: s.n = b; break;
            case purna_abi::NUMBER: s.num = num; break;
            case purna_abi::STRING:
                s.n = (uint32_t)str.size();
                s.ptr = (uint32_t)(uintptr_t)str.data();
                break;
            case purna_abi::ARRAY:
            case purna_abi::DICTIONARY:
                encoded.resize(items.size());
                for (size_t i=0; i<items.size(); ++i) items[i].Encode(encoded[i]);
                s.n = (uint32_t)items.size();
                s.ptr = (uint32_t)(uintptr_t)encoded.data();
                break;
            case purna_abi::REF: s.n = handle; break;
            case purna_abi::VEC3:
            case purna_abi::CFRAME: std::memcpy(s.f, f, sizeof f); break;
            default: s.tag = purna_abi::NIL;
        }
    }
    // Takes ownership of host-malloc'd memory referenced by the slot.
    static Value Decode(const purna_abi::Slot& s) {
        Value v;
        v.tag = (purna_abi::Tag)s.tag;
        switch (s.tag) {
            case purna_abi::BOOL: v.b = s.n != 0; break;
            case purna_abi::NUMBER: v.num = s.num; break;
            case purna_abi::STRING: {
                char* p = (char*)(uintptr_t)s.ptr;
                v.str.assign(p, s.n);
                std::free(p);
                break;
            }
            case purna_abi::REF: v.handle = s.n; break;
            case purna_abi::VEC3:
            case purna_abi::CFRAME: std::memcpy(v.f, s.f, sizeof v.f); break;
            case purna_abi::ARRAY: {
                auto* a = (purna_abi::Slot*)(uintptr_t)s.ptr;
                for (uint32_t i = 0; i < s.n; ++i) v.items.push_back(Decode(a[i]));
                std::free(a);
                break;
            }
            default: v.tag = purna_abi::NIL;
        }
        return v;
    }
};

using Args = std::vector<Value>;
namespace purna {
struct InvokeError { std::string message; };
struct InvokeResult {
    bool ok;
    Args values;
    std::string error;
};
} // namespace purna

inline Value Call(uint32_t handle, const std::string& name, const Args& args) {
    std::vector<purna_abi::Slot> slots(args.size() + 1);
    for (size_t i = 0; i < args.size(); ++i) args[i].Encode(slots[i]);
    purna_abi::Slot out{};
    purna_abi::p_call(handle, name.data(), (uint32_t)name.size(), slots.data(),
                      (uint32_t)args.size(), &out);
    return Value::Decode(out);
}
inline Value StaticCall(const std::string& ns, const std::string& fn, const Args& args) {
    std::vector<purna_abi::Slot> slots(args.size() + 1);
    for (size_t i = 0; i < args.size(); ++i) args[i].Encode(slots[i]);
    purna_abi::Slot out{};
    purna_abi::p_static_call(ns.data(), (uint32_t)ns.size(), fn.data(), (uint32_t)fn.size(),
                             slots.data(), (uint32_t)args.size(), &out);
    return Value::Decode(out);
}

inline CFrame CFrame::Angles(float rx, float ry, float rz) {
    return StaticCall("CFrame", "Angles", {rx, ry, rz}).As<CFrame>();
}

// A property being read or assigned: `part["Anchored"] = true; Vector3 p = part["Position"];`
class Prop {
    uint32_t h_;
    std::string key_;
public:
    Prop(uint32_t h, std::string key) : h_(h), key_(std::move(key)) {}
    Prop& operator=(const Value& v) {
        purna_abi::Slot s;
        v.Encode(s);
        purna_abi::p_set(h_, key_.data(), (uint32_t)key_.size(), &s);
        return *this;
    }
    Prop& operator=(const Prop& o) { return *this = static_cast<Value>(o); }
    operator Value() const {
        purna_abi::Slot out{};
        purna_abi::p_get(h_, key_.data(), (uint32_t)key_.size(), &out);
        return Value::Decode(out);
    }
    template <class T> T As() const { return static_cast<Value>(*this).As<T>(); }
    template <class T, class = std::enable_if_t<!std::is_same_v<T, Value>>> operator T() const {
        return As<T>();
    }
};

namespace purna_detail {
// Ids are never reused, so a stale copy of a Connection cannot disconnect a newer one.
inline std::map<uint32_t, std::function<void(const Args&)>>& callbacks() {
    static std::map<uint32_t, std::function<void(const Args&)>> v;
    return v;
}
inline uint32_t next_callback = 0;
}  // namespace purna_detail

class Connection {
    int32_t id_ = -1;
    uint32_t callback_ = 0;
public:
    Connection() = default;
    Connection(int32_t id, uint32_t callback) : id_(id), callback_(callback) {}
    void Disconnect() {
        if (id_ >= 0) {
            purna_abi::p_disconnect(id_);
            purna_detail::callbacks().erase(callback_);  // also drops queued deliveries
        }
        id_ = -1;
    }
    bool Connected() const { return id_ >= 0 && purna_detail::callbacks().count(callback_); }
};

// Any scene object (or service / result record the engine hands out).
class Instance {
    uint32_t h_ = 0;
public:
    Instance() = default;
    explicit Instance(uint32_t h) : h_(h) {}
    uint32_t Handle() const { return h_; }
    bool Valid() const { return h_ != 0; }
    explicit operator bool() const { return h_ != 0; }
    bool operator==(const Instance& o) const { return h_ == o.h_; }
    bool operator!=(const Instance& o) const { return h_ != o.h_; }

    static Instance New(const std::string& cls, Instance parent) {
        return StaticCall("Instance", "new", {cls, Value(parent)}).As<Instance>();
    }
    static Instance New(const std::string& cls) {
        return StaticCall("Instance", "new", {cls}).As<Instance>();
    }

    Prop operator[](const std::string& key) const { return Prop(h_, key); }
    template <class T> T Get(const std::string& key) const { return Prop(h_, key).As<T>(); }
    void Set(const std::string& key, const Value& v) const { Prop(h_, key) = v; }

    // Generic method call: part.Call("FindFirstChild", {"Door"}).
    Value Call(const std::string& method, const Args& args = {}) const {
        return ::Call(h_, method, args);
    }
    Instance FindFirstChild(const std::string& name) const {
        return Call("FindFirstChild", {name}).As<Instance>();
    }
    Instance WaitForChild(const std::string& name) const {
        return Call("WaitForChild", {name}).As<Instance>();
    }
    Instance FindFirstChildOfClass(const std::string& cls) const {
        return Call("FindFirstChildOfClass", {cls}).As<Instance>();
    }
    Instance GetService(const std::string& name) const {
        return Call("GetService", {name}).As<Instance>();
    }
    std::vector<Instance> GetChildren() const { return List(Call("GetChildren")); }
    std::vector<Instance> GetDescendants() const { return List(Call("GetDescendants")); }
    Instance Clone() const { return Call("Clone").As<Instance>(); }
    void Destroy() const { Call("Destroy"); }
    bool IsA(const std::string& cls) const { return Call("IsA", {cls}).As<bool>(); }
    std::string Name() const { return Get<std::string>("Name"); }
    std::string ClassName() const { return Get<std::string>("ClassName"); }
    Instance Parent() const { return Get<Instance>("Parent"); }
    void SetParent(Instance p) const { Set("Parent", Value(p)); }

    // part.Connect("Touched", [](Instance other) {...}); accepted callback shapes:
    // (), (Instance), (double), (const Args&). Callbacks run after the current script entry.
    template <class F> Connection Connect(const std::string& event, F fn) const {
        std::function<void(const Args&)> cb;
        if constexpr (std::is_invocable_v<F, const Args&>) {
            cb = fn;
        } else if constexpr (std::is_invocable_v<F, Instance>) {
            cb = [fn](const Args& a) { fn(a.empty() ? Instance() : a[0].As<Instance>()); };
        } else if constexpr (std::is_invocable_v<F, double>) {
            cb = [fn](const Args& a) { fn(a.empty() ? 0.0 : a[0].As<double>()); };
        } else {
            static_assert(std::is_invocable_v<F>,
                          "callback must take (), (Instance), (double) or (const Args&)");
            cb = [fn](const Args&) { fn(); };
        }
        const uint32_t key = purna_detail::next_callback++;
        purna_detail::callbacks()[key] = std::move(cb);
        return Connection(
            purna_abi::p_connect(h_, event.data(), (uint32_t)event.size(), key), key);
    }
    // Handlers return one or more values. A request is delivered to the
    // owning module without re-entering its running WebAssembly stack.
    template<class F> Connection OnInvoke(const std::string& event, F handler) const {
        return Connect(event, [self=*this, handler](const Args& args) {
            auto reply = handler(Args(args.begin()+1, args.end()));
            if constexpr (std::is_same_v<decltype(reply), purna::InvokeError>) {
                self.Call("Reject", {args.at(0), reply.message});
            } else {
                reply.insert(reply.begin(), args.at(0));
                self.Call("Respond", reply);
            }
        });
    }
    // Like Connect, but disconnects before running the callback the first time.
    template <class F> Connection Once(const std::string& event, F fn) const {
        auto connection = std::make_shared<Connection>();
        *connection = Connect(event, [connection, fn](const Args& a) {
            connection->Disconnect();
            if constexpr (std::is_invocable_v<F, const Args&>) fn(a);
            else if constexpr (std::is_invocable_v<F, Instance>)
                fn(a.empty() ? Instance() : a[0].template As<Instance>());
            else if constexpr (std::is_invocable_v<F, double>)
                fn(a.empty() ? 0.0 : a[0].template As<double>());
            else fn();
        });
        return *connection;
    }

private:
    static std::vector<Instance> List(const Value& v) {
        std::vector<Instance> out;
        for (const Value& i : v.items)
            if (i.tag == purna_abi::REF) out.emplace_back(i.handle);
        return out;
    }
};

inline Value::Value(const Instance& i) {
    if (i.Valid()) {
        tag = purna_abi::REF;
        handle = i.Handle();
    }
}

template <class T> T Value::As() const {
    if constexpr (std::is_same_v<T, Value>) return *this;
    else if constexpr (std::is_same_v<T, bool>)
        return tag == purna_abi::BOOL ? b : (tag != purna_abi::NIL);
    else if constexpr (std::is_arithmetic_v<T>)
        return tag == purna_abi::NUMBER ? (T)num : (T)0;
    else if constexpr (std::is_same_v<T, std::string>) return str;
    else if constexpr (std::is_same_v<T, Vector3>) return Vector3{f[0], f[1], f[2]};
    else if constexpr (std::is_same_v<T, Color3>) return Color3{f[0], f[1], f[2]};
    else if constexpr (std::is_same_v<T, Vector2>) return Vector2{f[0], f[1]};
    else if constexpr (std::is_same_v<T, UDim>)
        return items.size() < 2 ? UDim{} : UDim{(float)items[0].num, (float)items[1].num};
    else if constexpr (std::is_same_v<T, UDim2>)
        return items.size() < 4 ? UDim2{}
                                : UDim2{(float)items[0].num, (float)items[1].num,
                                        (float)items[2].num, (float)items[3].num};
    else if constexpr (std::is_same_v<T, CFrame>) {
        CFrame c;
        c.p = {f[0], f[1], f[2]};
        for (int i = 0; i < 9; ++i) c.m[i] = f[3 + i];
        return c;
    } else if constexpr (std::is_same_v<T, Instance>)
        return tag == purna_abi::REF ? Instance(handle) : Instance();
    else static_assert(sizeof(T) == 0, "unsupported Value conversion");
}

namespace purna {
inline Instance global(const char* name) {
    purna_abi::Slot out{};
    purna_abi::p_global(name, (uint32_t)std::strlen(name), &out);
    return Value::Decode(out).As<Instance>();
}
inline Instance game() { return global("game"); }
inline Instance workspace() { return global("workspace"); }
inline Instance script() { return global("script"); }
inline void Print(const std::string& s) { purna_abi::p_log(0, s.data(), (uint32_t)s.size()); }
inline void Warn(const std::string& s) { purna_abi::p_log(1, s.data(), (uint32_t)s.size()); }
}  // namespace purna

// Waiting without blocking the engine: frame-based C++20 coroutines.
//
//     purna::Task blink(Instance part) {
//         co_await purna::task::wait(1.0);                   // task.wait(1)
//         Args hit = co_await purna::NextEvent(part, "Touched"); // part.Touched:Wait()
//     }
//
// Timers advance with the frame time, just before Update. Call a Task function to start it.
namespace purna {
// Return type of a coroutine script function. It starts at once and frees itself when done.
struct Task {
    struct promise_type {
        Task get_return_object() { return {}; }
        std::suspend_never initial_suspend() noexcept { return {}; }
        std::suspend_never final_suspend() noexcept { return {}; }
        void return_void() {}
        void unhandled_exception() { std::abort(); }
    };
};

namespace task {
namespace detail {
struct Timer {
    double at;
    std::function<void()> run;
};
// Keyed by id; ids grow, so equal deadlines run in the order they were scheduled.
inline std::map<uint32_t, Timer>& timers() {
    static std::map<uint32_t, Timer> t;
    return t;
}
inline double now = 0;
inline uint32_t next_id = 1;
inline std::vector<std::function<void()>> afterTimers;
inline void step(double dt) {
    now += dt;
    std::vector<std::pair<double, uint32_t>> due;
    for (const auto& [id, timer] : timers())
        if (timer.at <= now + 1e-9) due.emplace_back(timer.at, id);
    // Deadline first, then scheduling order. Timers added by these run next frame.
    for (size_t i = 1; i < due.size(); ++i)
        for (size_t j = i; j > 0 && due[j] < due[j - 1]; --j) std::swap(due[j], due[j - 1]);
    for (const auto& [at, id] : due) {
        auto found = timers().find(id);
        if (found == timers().end()) continue;  // cancelled by an earlier timer
        auto run = std::move(found->second.run);
        timers().erase(found);
        run();
    }
    auto poll = std::exchange(afterTimers, {});
    for (auto& f : poll) f();
}
}  // namespace detail

inline double time() { return detail::now; }
// task.delay: returns an id for cancel().
inline uint32_t delay(double seconds, std::function<void()> fn) {
    const uint32_t id = detail::next_id++;
    detail::timers()[id] = {detail::now + (seconds > 0 ? seconds : 0), std::move(fn)};
    return id;
}
inline uint32_t defer(std::function<void()> fn) { return delay(0, std::move(fn)); }
inline void spawn(const std::function<void()>& fn) { fn(); }
inline bool cancel(uint32_t id) { return detail::timers().erase(id) != 0; }

struct WaitAwaiter {
    double seconds, start = 0;
    bool await_ready() const noexcept { return false; }
    void await_suspend(std::coroutine_handle<> h) {
        start = detail::now;
        delay(seconds, [h] { h.resume(); });
    }
    double await_resume() const { return detail::now - start; }  // elapsed, like task.wait
};
// co_await task::wait(t). With no argument, resumes on the next frame.
inline WaitAwaiter wait(double seconds = 0) { return {seconds}; }
}  // namespace task

// co_await NextEvent(instance, "Touched") resumes with the signal's arguments.
struct NextEvent {
    Instance source;
    std::string event;
    Args result;
    NextEvent(Instance source, std::string event) : source(source), event(std::move(event)) {}
    bool await_ready() const noexcept { return false; }
    void await_suspend(std::coroutine_handle<> h) {
        source.Once(event, [this, h](const Args& a) {
            result = a;
            h.resume();
        });
    }
    Args await_resume() { return std::move(result); }
};
struct TryInvoke : NextEvent {
    TryInvoke(Instance object, const std::string& method, const Args& args = {})
        : NextEvent(object.Call(method, args).As<Instance>(), "Result") {}
    InvokeResult await_resume() {
        if (result.empty() || !result.front().As<bool>())
            return {false, {}, result.size() > 1 ? result[1].str : "invoke failed"};
        result.erase(result.begin());
        return {true, std::move(result), {}};
    }
};
struct Invoke : TryInvoke {
    using TryInvoke::TryInvoke;
    Args await_resume() {
        auto reply = TryInvoke::await_resume();
        if (!reply.ok) {
            Warn(reply.error);
            __builtin_trap();
        }
        return std::move(reply.values);
    }
};
struct ChildAwaiter {
    Instance parent;
    std::string name;
    double deadline;
    Instance result;
    bool await_ready() {
        result = parent.FindFirstChild(name);
        return result.Valid() || task::detail::now >= deadline;
    }
    void await_suspend(std::coroutine_handle<> h) {
        task::detail::afterTimers.emplace_back([this,h] {
            if (await_ready()) h.resume();
            else await_suspend(h);
        });
    }
    Instance await_resume() { return result; }
};
inline ChildAwaiter WaitForChild(Instance parent, std::string name, double timeout = INFINITY) {
    return {parent, std::move(name), task::detail::now + timeout, {}};
}
struct RaycastParams {
    Args FilterDescendantsInstances;
    int FilterType = 0, MaxParts = 0;
    bool RespectCanCollide = false;
    std::string CollisionGroup = "Default";
    void AddToFilter(Instance i) { FilterDescendantsInstances.emplace_back(i); }
    operator Value() const {
        return Value::Dictionary({{"FilterDescendantsInstances", FilterDescendantsInstances},
            {"FilterType",FilterType},{"MaxParts",MaxParts},{"RespectCanCollide",RespectCanCollide},
            {"CollisionGroup",CollisionGroup}});
    }
};
using OverlapParams = RaycastParams;
// Two-bone IK on a rigged MeshPart: the chain ending at `bone` reaches the world `target`.
struct IKGoal {
    std::string bone;
    Vector3 target;
    float weight = 1;
};
inline void SetIK(const Instance& mesh, const std::vector<IKGoal>& goals) {
    std::string text;
    for (const auto& g : goals) {
        text += g.bone;
        for (float n : {g.target.x, g.target.y, g.target.z, g.weight})
            text += "\t" + std::to_string(n);
        text += "\n";
    }
    mesh.Set("AnimationIK", text);
}
enum class NormalId { Right, Top, Back, Left, Bottom, Front };
enum class AnimationPriority { Idle, Movement, Action, Action2, Action3, Action4, Core };
enum class Material { Plastic, Wood, Metal, Concrete, Grass, Glass, Neon, Brick, Marble, Asphalt, Basalt, Cardboard, Carpet, CeramicTiles, ClayRoofTiles, Cobblestone, CorrodedMetal, CrackedLava, DiamondPlate, Fabric, Foil, Glacier, Granite, Ground, Ice, LeafyGrass, Leather, Limestone, Mud, Pavement, Pebble, Plaster, Rock, RoofShingles, Rubber, Salt, Sand, Sandstone, Slate, Snow, WoodPlanks };
struct TweenInfo {
    double Time;
    operator Value() const { return Value::Dictionary({{"Time",Time}}); }
};
}  // namespace purna

namespace purna {
// Floor waypoints around anchored obstacles; empty when there is no route.
inline std::vector<Vector3> FindPath(Vector3 start, Vector3 goal, Instance ignore = Instance()) {
    Value agent = Value::Dictionary({{"Ignore", Value(ignore)}});
    Value result = game().GetService("PathfindingService").Call("FindPath", {start, goal, agent});
    std::vector<Vector3> path;
    for (const Value& point : result.items) path.push_back(point.As<Vector3>());
    return path;
}
// Path that may include jumps onto ledges up to `jump` studs high.
inline std::vector<Vector3> FindJumpPath(Vector3 start, Vector3 goal, Instance ignore = Instance(),
                                         float jump = 5) {
    Value agent = Value::Dictionary({{"Ignore", Value(ignore)}, {"AgentJumpHeight", Value(jump)}});
    Value result = game().GetService("PathfindingService").Call("FindPath", {start, goal, agent});
    std::vector<Vector3> path;
    for (const Value& point : result.items) path.push_back(point.As<Vector3>());
    return path;
}
// Walks a character (a Model with a Humanoid) there, jumping over what blocks it.
inline void MoveTo(Instance humanoid, Vector3 position) { humanoid.Call("MoveTo", {position}); }
inline bool IsMoving(Instance humanoid) { return humanoid.Get<bool>("Moving"); }
// Graphics switches, stored on Lighting. shadows: 0 off, 1 low, 2 high.
struct Graphics {
    int shadows = 2;
    bool ambientOcclusion = false;
    bool fog = true;
    bool reflections = true;
    bool indirectLighting = false;
    bool levelOfDetail = true;
};
inline void SetGraphics(const Graphics& g) {
    auto lighting = game().GetService("Lighting");
    lighting.Set("ShadowQuality", g.shadows);
    lighting.Set("AmbientOcclusion", g.ambientOcclusion);
    lighting.Set("FogEnabled", g.fog);
    lighting.Set("ReflectionsEnabled", g.reflections);
    lighting.Set("IndirectLighting", g.indirectLighting);
    lighting.Set("LevelOfDetail", g.levelOfDetail);
}
// Regional loading: only the area within `radius` studs is drawn, and unanchored parts that
// are farther than that from the player wait until the player comes back.
inline void SetStreaming(bool enabled, float radius = 1024) {
    workspace().Set("StreamingTargetRadius", radius);
    workspace().Set("StreamingEnabled", enabled);
}
inline bool CanSee(Instance eye, Instance target, float range = 60, float fov = 120) {
    return game().GetService("PathfindingService")
        .Call("CanSee", {Value(eye), Value(target), range, fov}).As<bool>();
}
inline void MakeNoise(Vector3 position, float radius = 30) {
    game().GetService("PathfindingService").Call("MakeNoise", {position, radius});
}
// Moves an anchored part along `path` at `speed`; `hover` is its height above the floor.
inline bool MoveAlong(Instance part, std::vector<Vector3>& path, float speed, float dt,
                      float hover) {
    float budget = speed * dt;
    Vector3 position = part.Get<Vector3>("Position");
    while (!path.empty() && budget > 0) {
        Vector3 to = path.front() + Vector3(0, hover, 0) - position;
        float distance = to.Magnitude();
        if (distance <= budget) {
            position = position + to;
            budget -= distance;
            path.erase(path.begin());
        } else {
            position = position + to * (budget / distance);
            budget = 0;
        }
    }
    part.Set("Position", position);
    return !path.empty();
}
}  // namespace purna

namespace purna {
inline bool WasKeyPressed(const std::string& key) {
    return game().GetService("UserInputService").Call("WasKeyPressed",{key}).b;
}
inline bool IsKeyDown(const std::string& key) {
    return game().GetService("UserInputService").Call("IsKeyDown",{key}).b;
}

// Virtual pixels, opaque 0xRRGGBB colors. Present once after recording the frame.
class Canvas2D {
    std::string commands;
    int width, height;
    float cx=0, cy=0, remaining=0, amplitude=0, phase=0;
    int dx=0, dy=0;
    void number(int v) {
        char buf[16]; auto end=buf+sizeof(buf), p=end;
        unsigned n=v<0 ? 0u-static_cast<unsigned>(v) : static_cast<unsigned>(v);
        do { *--p=static_cast<char>('0'+n%10); n/=10; } while(n);
        if(v<0)*--p='-';
        commands.append(p,end);
        commands+=' ';
    }
    void line(char op, std::initializer_list<int> args, const std::string& text={}) {
        if(text.find_first_of("\r\n")!=std::string::npos) return;
        commands+=op;
        for(int i:args) number(i);
        commands+=text;
        commands+='\n';
    }
public:
    explicit Canvas2D(int w=320,int h=180):width(w),height(h){}
    void follow(float x,float y){cx=x-width*.5f;cy=y-height*.5f;}
    void camera(float x,float y){cx=x;cy=y;}
    void shake(float pixels,float seconds){amplitude=pixels;remaining=seconds;}
    void begin(float dt=0,int background=0x101522){
        commands.clear();
        phase+=dt;
        dx=std::lround(-cx+(remaining>0?amplitude*std::sin(phase*131):0));
        dy=std::lround(-cy+(remaining>0?amplitude*std::cos(phase*107):0));
        remaining-=dt;
        line('B',{width,height,background});
    }
    void drawRect(int x,int y,int w,int h,int rgb){line('R',{x+dx,y+dy,w,h,rgb});}
    void drawSprite(const std::string& png,int x,int y,int w,int h,
                    int sx=0,int sy=0,int sw=0,int sh=0){
        line('S',{x+dx,y+dy,w,h,sx,sy,sw,sh},png);
    }
    void drawTilemap(const std::string& csv,const std::string& png,int tile,int x=0,int y=0){
        if(csv.find('\t')==std::string::npos) line('M',{x+dx,y+dy,tile},csv+"\t"+png);
    }
    // Text is in screen space so the HUD stays fixed during camera movement.
    void drawText(const std::string& text,int x,int y,int rgb=0xffffff,int scale=1){
        line('T',{x,y,scale,rgb},text);
    }
    void present()const {game().GetService("RunService").Call("Present2D",{commands});}
    void hide(){commands.clear();present();}
};
inline Instance PlayMusic(const std::string& file,float volume=1){
    auto sound=Instance::New("Sound",workspace());
    sound.Set("SoundId",file); sound.Set("Looped",true);
    sound.Set("Volume",volume); sound.Call("Play"); return sound;
}
inline void FadeVolume(Instance sound,float volume,float seconds){
    if(seconds<=0){sound.Set("Volume",volume);return;}
    game().GetService("TweenService").Call("Create",
        {sound,TweenInfo{seconds},Value::Dictionary({{"Volume",volume}})}).As<Instance>().Call("Play");
}
} // namespace purna

void Start() __attribute__((weak));
void Update(float) __attribute__((weak));

extern "C" {
__attribute__((export_name("purna_start"))) inline void purna_start() {
    if (Start) Start();
}
__attribute__((export_name("purna_update"))) inline void purna_update(float dt) {
    purna::task::detail::step(dt);
    if (Update) Update(dt);
}
__attribute__((export_name("purna_dispatch"))) inline void purna_dispatch(
    uint32_t id, purna_abi::Slot* slots, uint32_t n) {
    Args args;
    for (uint32_t i = 0; i < n; ++i) args.push_back(Value::Decode(slots[i]));
    std::free(slots);  // the host allocated the slot array
    auto& list = purna_detail::callbacks();
    auto found = list.find(id);
    if (found == list.end()) return;
    auto callback = found->second;  // it may disconnect itself while running
    callback(args);
}
}
