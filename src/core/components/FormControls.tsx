import { forwardRef, type InputHTMLAttributes, type ReactNode, type SelectHTMLAttributes } from "react";
import { ChevronDown } from "lucide-react";
import { cn } from "@/core/utils/cn";

const fieldBase =
  "min-h-10 w-full rounded-control border border-line-strong bg-surface px-3 text-sm text-fg " +
  "disabled:cursor-not-allowed disabled:bg-sunken disabled:text-fg-muted read-only:bg-sunken";

export interface SelectProps extends SelectHTMLAttributes<HTMLSelectElement> {
  options: readonly { value: string; label: string }[];
}

/** Native select (best keyboard and screen-reader support) with brand styling. */
export const Select = forwardRef<HTMLSelectElement, SelectProps>(function Select({ options, className, ...props }, ref) {
  return (
    <div className={cn("relative w-full @lg:w-64", className)}>
      <select ref={ref} className={cn(fieldBase, "appearance-none pr-9")} {...props}>
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
      <ChevronDown aria-hidden className="pointer-events-none absolute top-1/2 right-3 size-4 -translate-y-1/2 text-fg-muted" />
    </div>
  );
});

export interface TextFieldProps extends InputHTMLAttributes<HTMLInputElement> {
  /** Optional trailing action (e.g. a Copy button). */
  action?: ReactNode;
}

export const TextField = forwardRef<HTMLInputElement, TextFieldProps>(function TextField({ action, className, ...props }, ref) {
  return (
    <div className={cn("flex w-full gap-2", className)}>
      <input ref={ref} className={cn(fieldBase, "min-w-0 flex-1 font-mono text-[0.8125rem]")} {...props} />
      {action}
    </div>
  );
});

export interface SliderProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "type"> {
  /** Text under the track describing the ends, e.g. ["Fewer", "More"]. */
  ends?: [string, string];
}

export const Slider = forwardRef<HTMLInputElement, SliderProps>(function Slider({ ends, className, ...props }, ref) {
  return (
    <div className={cn("w-full @lg:w-64", className)}>
      <input
        ref={ref}
        type="range"
        className="h-2 w-full cursor-pointer accent-[var(--vx-accent)] disabled:cursor-not-allowed disabled:opacity-50"
        {...props}
      />
      {ends ? (
        <div aria-hidden className="mt-1 flex justify-between text-xs text-fg-muted">
          <span>{ends[0]}</span>
          <span>{ends[1]}</span>
        </div>
      ) : null}
    </div>
  );
});
