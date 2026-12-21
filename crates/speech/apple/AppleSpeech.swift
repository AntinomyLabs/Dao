// Apple's on-device speech recognizer (SpeechAnalyzer, macOS 26 and later) for the Rust side, as
// plain C functions. Each call blocks its caller, a worker thread, until the async work is done.
// The ideas follow ElegantWhisper's SpeechEngine, without its streaming: Dao hands over the whole
// recording at once.

import AVFoundation
import Foundation
import Speech

// Result codes, as bridge.rs reads them.
private let ok: Int32 = 0
private let setupFailed: Int32 = 1
private let engineFailed: Int32 = 2

/// A problem the user can fix: a language the system does not support, a missing model.
private struct SetupError: Error, CustomStringConvertible {
    let description: String
}

@_cdecl("dao_speech_available")
public func daoSpeechAvailable() -> Bool {
    if #available(macOS 26.0, *) { return true }
    return false
}

/// Resolves the language and has the system install its model if it has not yet.
@_cdecl("dao_speech_prepare")
public func daoSpeechPrepare(
    _ locale: UnsafePointer<CChar>,
    _ message: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>
) -> Int32 {
    let id = String(cString: locale)
    return blocking(message) {
        guard #available(macOS 26.0, *) else { throw SetupError(description: "Apple's recognizer needs macOS 26") }
        _ = try await Engine.ready(localeId: id)
        return ""
    }
}

/// Turns mono float samples into text. `hints` holds words to expect, one per line.
@_cdecl("dao_speech_transcribe")
public func daoSpeechTranscribe(
    _ samples: UnsafePointer<Float>,
    _ count: Int,
    _ sampleRate: Double,
    _ locale: UnsafePointer<CChar>,
    _ hints: UnsafePointer<CChar>,
    _ text: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>
) -> Int32 {
    let audio = Array(UnsafeBufferPointer(start: samples, count: count))
    let id = String(cString: locale)
    let words = String(cString: hints).split(separator: "\n").map(String.init)
    // Far more than it takes. The first time in a language, macOS may still be fetching its model,
    // and the texts of later dictations wait for this one.
    let limit = 20 + Double(count) / sampleRate
    return blocking(text, limit: limit) {
        guard #available(macOS 26.0, *) else { throw SetupError(description: "Apple's recognizer needs macOS 26") }
        return try await Engine.transcribe(audio, sampleRate: sampleRate, localeId: id, hints: words)
    }
}

@_cdecl("dao_speech_free")
public func daoSpeechFree(_ text: UnsafeMutablePointer<CChar>?) {
    free(text)
}

/// Runs `work` and waits for it, at most `limit` seconds. Its text, or the error's, goes to `out`,
/// owned by the caller.
private func blocking(
    _ out: UnsafeMutablePointer<UnsafeMutablePointer<CChar>?>,
    limit: Double? = nil,
    _ work: @escaping @Sendable () async throws -> String
) -> Int32 {
    let done = DispatchSemaphore(value: 0)
    let box = ResultBox()
    let task = Task.detached {
        do {
            box.result = .success(try await work())
        } catch {
            box.result = .failure(error)
        }
        done.signal()
    }
    let deadline: DispatchTime = limit.map { .now() + $0 } ?? .distantFuture
    guard done.wait(timeout: deadline) == .success else {
        task.cancel()
        out.pointee = strdup("timed out")
        return engineFailed
    }
    switch box.result {
    case .success(let text):
        out.pointee = strdup(text)
        return ok
    case .failure(let error as SetupError):
        out.pointee = strdup(error.description)
        return setupFailed
    case .failure(let error):
        out.pointee = strdup(error.localizedDescription)
        return engineFailed
    }
}

/// Written by one task before the semaphore is signalled, read after: never at the same time.
private final class ResultBox: @unchecked Sendable {
    var result: Result<String, Error> = .success("")
}

@available(macOS 26.0, *)
private enum Engine {
    /// The newer general model where it covers the language, else the classic dictation model.
    enum Module {
        case speech(SpeechTranscriber)
        case dictation(DictationTranscriber)

        var module: any SpeechModule {
            switch self {
            case .speech(let transcriber): transcriber
            case .dictation(let transcriber): transcriber
            }
        }

        /// The final text, once the analyzer has finished.
        func text() async throws -> String {
            var text = ""
            switch self {
            case .speech(let transcriber):
                for try await result in transcriber.results where result.isFinal {
                    text += String(result.text.characters)
                }
            case .dictation(let transcriber):
                for try await result in transcriber.results where result.isFinal {
                    text += String(result.text.characters)
                }
            }
            return text
        }
    }

    /// A new module for the language, with the system's model for it installed.
    static func ready(localeId: String) async throws -> Module {
        let wanted = Locale(identifier: localeId)
        let module: Module
        if SpeechTranscriber.isAvailable, let locale = await SpeechTranscriber.supportedLocale(equivalentTo: wanted) {
            module = .speech(SpeechTranscriber(locale: locale, preset: .transcription))
        } else if let locale = await DictationTranscriber.supportedLocale(equivalentTo: wanted) {
            module = .dictation(DictationTranscriber(locale: locale, preset: .shortDictation))
        } else {
            throw SetupError(description: "Apple's recognizer does not support \(localeId)")
        }
        try await install(module.module, localeId: localeId)
        return module
    }

    static func install(_ module: any SpeechModule, localeId: String) async throws {
        switch await AssetInventory.status(forModules: [module]) {
        case .installed:
            return
        case .unsupported:
            throw SetupError(description: "Apple's recognizer does not support \(localeId)")
        default:
            break
        }
        do {
            try await AssetInventory.assetInstallationRequest(supporting: [module])?.downloadAndInstall()
        } catch {
            throw SetupError(description: "macOS could not install its speech model for \(localeId): \(error.localizedDescription)")
        }
    }

    static func transcribe(_ samples: [Float], sampleRate: Double, localeId: String, hints: [String]) async throws -> String {
        let module = try await ready(localeId: localeId)
        guard let format = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: [module.module]) else {
            throw SetupError(description: "Apple's recognizer has no audio format for this recording")
        }
        let buffer = try convert(samples, sampleRate: sampleRate, to: format)
        let analyzer = SpeechAnalyzer(modules: [module.module])
        if !hints.isEmpty {
            let context = AnalysisContext()
            context.contextualStrings[.general] = hints
            try await analyzer.setContext(context)
        }
        async let text = module.text()
        let (input, feed) = AsyncStream<AnalyzerInput>.makeStream()
        feed.yield(AnalyzerInput(buffer: buffer))
        feed.finish()
        _ = try await analyzer.analyzeSequence(input)
        try await analyzer.finalizeAndFinishThroughEndOfInput()
        return tidy(try await text)
    }

    /// The recognizer puts spaces around Chinese punctuation; none belong there.
    static func tidy(_ text: String) -> String {
        text
            .replacingOccurrences(of: "\\s+(?=[，。！？；：、）」』》])", with: "", options: .regularExpression)
            .replacingOccurrences(of: "(?<=[，。！？；：、（「『《])\\s+", with: "", options: .regularExpression)
            .trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// The recording as one buffer in the format the analyzer wants.
    static func convert(_ samples: [Float], sampleRate: Double, to format: AVAudioFormat) throws -> AVAudioPCMBuffer {
        guard
            let source = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: sampleRate, channels: 1, interleaved: false),
            let input = AVAudioPCMBuffer(pcmFormat: source, frameCapacity: AVAudioFrameCount(samples.count))
        else { throw SetupError(description: "cannot hold the recording") }
        input.frameLength = AVAudioFrameCount(samples.count)
        samples.withUnsafeBufferPointer { input.floatChannelData![0].update(from: $0.baseAddress!, count: samples.count) }
        if source == format { return input }

        guard let converter = AVAudioConverter(from: source, to: format) else {
            throw SetupError(description: "cannot convert the recording for Apple's recognizer")
        }
        let frames = AVAudioFrameCount((Double(samples.count) * format.sampleRate / sampleRate).rounded(.up)) + 1
        guard let output = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: frames) else {
            throw SetupError(description: "cannot hold the converted recording")
        }
        let given = GivenOnce()
        var failure: NSError?
        converter.convert(to: output, error: &failure) { _, status in
            if given.done {
                status.pointee = .endOfStream
                return nil
            }
            given.done = true
            status.pointee = .haveData
            return input
        }
        if let failure { throw failure }
        return output
    }
}

/// The converter asks for input until told the stream ended; the recording is given once.
private final class GivenOnce: @unchecked Sendable {
    var done = false
}
