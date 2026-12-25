#include <Purna.hpp>
#include <sstream>
using namespace purna;
using I = Instance;
using V = Vector3;
using S = std::string;
#define check(...)                                                                                 \
    do {                                                                                           \
        if (!(__VA_ARGS__)) {                                                                      \
            Warn(#__VA_ARGS__);                                                                    \
            __builtin_trap();                                                                      \
        }                                                                                          \
    } while (0)
template <class... T> void P(T... values) {
    std::ostringstream out;
    out << std::boolalpha;
    int n = 0;
    ((out << (n++ ? " " : "") << values), ...);
    Print(out.str());
}
I child(I p, S name) {
    return p.FindFirstChild(name);
}
I ws() {
    return workspace();
}
I w(S name) {
    return child(ws(), name);
}
I service(S name) {
    return game().GetService(name);
}
I make(S name, I parent = workspace()) {
    return I::New(name, parent);
}
I ref(I p, S k) {
    return p.Get<I>(k);
}
bool flag(I p, S k) {
    return p.Get<bool>(k);
}
double num(I p, S k) {
    return p.Get<double>(k);
}
V vec(I p, S k) {
    return p.Get<V>(k);
}
S str(I p, S k) {
    return p.Get<S>(k);
}
bool test(I p, S k, Args args = {}) {
    return p.Call("?" + k, args).As<bool>();
}
Task run();
void Start() {
    run();
}
