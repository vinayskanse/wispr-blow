import { useEffect } from "react";
import Download from "./components/Download";
import Faq from "./components/Faq";
import Features from "./components/Features";
import Footer from "./components/Footer";
import Header from "./components/Header";
import Hero from "./components/Hero";
import Meetings from "./components/Meetings";
import Privacy from "./components/Privacy";
import Race from "./components/Race";
import Requirements from "./components/Requirements";
import Speed from "./components/Speed";
import Steps from "./components/Steps";
import Testimonials from "./components/Testimonials";
import Videos from "./components/Videos";

/* The page, top to bottom. To add a section, make a component and list it here. */
export default function App() {
  // The browser looked for #section before React had drawn it.
  useEffect(() => {
    if (location.hash) document.getElementById(location.hash.slice(1))?.scrollIntoView();
  }, []);

  return (
    <>
      <a className="skip" href="#main">
        Skip to content
      </a>
      <Header />
      <main id="main">
        <Hero />
        <Speed />
        <Race />
        <Steps />
        <Videos />
        <Features />
        <Meetings />
        <Testimonials />
        <Privacy />
        <Requirements />
        <Faq />
        <Download />
      </main>
      <Footer />
    </>
  );
}
