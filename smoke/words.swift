// words <text> <picture...>: the first picture in which the system reads this text, and the line. Nothing found: 1.
import Foundation
import Vision
let args = CommandLine.arguments
for path in args.dropFirst(2) {
  let ask = VNRecognizeTextRequest(); ask.recognitionLevel = .accurate; ask.usesLanguageCorrection = false; ask.recognitionLanguages = ["en-US"]
  do { try VNImageRequestHandler(url: URL(fileURLWithPath: path)).perform([ask]) } catch { print("\(path): \(error)"); continue }
  let lines = (ask.results ?? []).compactMap { $0.topCandidates(1).first?.string }
  if let line = lines.first(where: { $0.contains(args[1]) }) { print("\(path): \(line)"); exit(0) }
}
exit(1)
