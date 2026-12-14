import ReactDOM from "react-dom/client";
import Notetaker from "../pages/Notetaker";
import "../App.css";

document.body.classList.add("panel");
ReactDOM.createRoot(document.getElementById("root")!).render(<Notetaker compact />);
