import { configure } from "@testing-library/react";

// interval exists at runtime but is absent from the published types
(configure as (c: Record<string, unknown>) => void)({
  asyncUtilTimeout: 1000,
  interval: 1,
});

// jsdom's PointerEvent does not reliably set pointerType from EventInit.
// Override it so tests can dispatch events with a correct pointerType.
class PointerEvent extends MouseEvent {
  readonly pointerType: string;
  constructor(type: string, init: PointerEventInit = {}) {
    super(type, init);
    this.pointerType = init.pointerType ?? "";
  }
}
(globalThis as Record<string, unknown>).PointerEvent = PointerEvent;
