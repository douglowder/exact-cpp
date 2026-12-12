// The stdlib test app's glue (rt-test/stdlib): it lists no extensions.
#include "app_glue.h"

namespace app {

const char* const kName = "stdlib";

std::vector<rt::Extension*> extensions() { return {}; }

}  // namespace app
