// The options test app's glue (rt-test/options): it lists no extensions.
#include "app_glue.h"

namespace app {

const char* const kName = "options";

std::vector<rt::Extension*> extensions() { return {}; }

}  // namespace app
