import type { Metadata } from "next";
import { BooksView } from "@/features/books/views/BooksView";

export const metadata: Metadata = { title: "Books" };

export default function BooksPage() {
  return <BooksView />;
}
