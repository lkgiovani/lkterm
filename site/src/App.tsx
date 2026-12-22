import { Nav, Hero } from "@/components/Top";
import { Claude, Compare, Features, Shortcuts, Footer, GetIt, Points, Questions, Workspaces } from "@/components/Sections";

export default function App() {
  return (
    <>
      <Nav />
      <main>
        <Hero />
        <Points />
        <Features />
        <Shortcuts />
        <Workspaces />
        <Claude />
        <Compare />
        <Questions />
        <GetIt />
      </main>
      <Footer />
    </>
  );
}
