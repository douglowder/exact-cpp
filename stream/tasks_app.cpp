// The tasks test app's glue (rt-test/tasks): it lists no extensions.
#include "app_glue.h"

namespace app {

const char* const kName = "tasks";

std::vector<rt::Extension*> extensions() { return {}; }

}  // namespace app
