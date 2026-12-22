import type { ReactNode } from "react";
import { motion, useReducedMotion } from "framer-motion";
import { cn } from "@/lib/utils";

type ButtonProps = {
  href: string;
  children: ReactNode;
  variant?: "primary" | "outline";
  className?: string;
};

/** A link that looks like a button: white, or with a thin border. */
export function Button({ href, children, variant = "primary", className }: Readonly<ButtonProps>) {
  return (
    <a
      href={href}
      className={cn(
        "inline-flex h-11 items-center gap-2 rounded-lg px-5 text-[15px] font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-neon",
        variant === "primary" ? "bg-fg text-bg hover:bg-white" : "border border-line-strong text-fg hover:bg-muted",
        className
      )}
    >
      {children}
    </a>
  );
}

/** Comes up a little when it enters the screen. Still for reduced motion. */
export function Reveal({ children, className }: Readonly<{ children: ReactNode; className?: string }>) {
  const still = useReducedMotion();
  if (still) return <div className={className}>{children}</div>;
  return (
    <motion.div
      className={className}
      initial={{ opacity: 0, y: 24 }}
      whileInView={{ opacity: 1, y: 0 }}
      viewport={{ once: true, margin: "-80px" }}
      transition={{ duration: 0.5, ease: "easeOut" }}
    >
      {children}
    </motion.div>
  );
}

/** The centered title and text of a section. */
export function Heading({ title, children }: Readonly<{ title: string; children?: ReactNode }>) {
  return (
    <div className="mx-auto max-w-3xl text-center">
      <h2 className="text-[clamp(32px,5vw,56px)] leading-[1.05] font-semibold tracking-[-0.03em]">{title}</h2>
      {children && <p className="mt-5 text-[clamp(17px,1.8vw,20px)] leading-relaxed text-dim">{children}</p>}
    </div>
  );
}

export function Section({ id, children, className }: Readonly<{ id?: string; children: ReactNode; className?: string }>) {
  return (
    <section id={id} className={cn("px-4 py-[clamp(72px,10vw,140px)] sm:px-6", className)}>
      <div className="mx-auto max-w-[1200px]">{children}</div>
    </section>
  );
}
