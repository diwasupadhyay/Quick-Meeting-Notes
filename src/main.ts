import { mount } from "svelte";
import App from "./App.svelte";
import Toast from "./Toast.svelte";
import "./app.css";

// The reminder cards are separate windows running this same page.
const card = ["toast", "prompt"].includes(new URLSearchParams(location.search).get("view") ?? "");
mount(card ? Toast : App, { target: document.getElementById("app")! });
