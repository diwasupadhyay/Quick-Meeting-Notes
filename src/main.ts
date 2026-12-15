import { getCurrentWindow } from "@tauri-apps/api/window";
import { mount } from "svelte";
import App from "./App.svelte";
import Toast from "./Toast.svelte";
import "./app.css";

// The reminder cards are separate windows running this same page.
const card = ["toast", "prompt"].includes(getCurrentWindow().label);
mount(card ? Toast : App, { target: document.getElementById("app")! });
