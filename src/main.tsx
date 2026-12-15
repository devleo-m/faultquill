import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import CaptureOverlay from "./CaptureOverlay";
import Widget from "./Widget";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("Application root is missing");

const label = getCurrentWindow().label;
createRoot(root).render(
  <StrictMode>
    {label === "capture-overlay" ? (
      <CaptureOverlay />
    ) : label === "widget" ? (
      <Widget />
    ) : (
      <App />
    )}
  </StrictMode>,
);
