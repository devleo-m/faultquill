import { configure } from "@testing-library/react";

// interval exists at runtime but is absent from the published types
(configure as (c: Record<string, unknown>) => void)({
  asyncUtilTimeout: 1000,
  interval: 1,
});
