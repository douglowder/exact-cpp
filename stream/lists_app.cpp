// The lists test app's glue (rt-test/lists): it lists no extensions.
#include "app_glue.h"

namespace app {

const char* const kName = "lists";

std::vector<rt::Extension*> extensions() { return {}; }

}  // namespace app
