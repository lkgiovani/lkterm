import { Nav, Hero } from "@/components/Top";
import { Claude, Compare, Features, Footer, GetIt, Points, Questions, Workspaces } from "@/components/Sections";

export default function App() {
  return (
    <>
      <Nav />
      <main>
        <Hero />
        <Points />
        <Features />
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
