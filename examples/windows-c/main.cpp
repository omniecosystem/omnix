#include <omnix_core.h>

#include <cstdio>
#include <filesystem>
#include <memory>
#include <string_view>

static bool print_delta(void*, const uint8_t* text, size_t size) {
    return std::fwrite(text, 1, size, stdout) == size && std::fflush(stdout) == 0;
}

static int failure(char* error) {
    std::fprintf(stderr, "%s\n", error ? error : "Omnix request failed");
    omnix_string_free(error);
    return 1;
}

int wmain(int argc, wchar_t** argv) {
    char* error = nullptr;
    if (argc == 2 && std::wstring_view(argv[1]) == L"--check") {
        auto* invalid = omnix_model_open(nullptr, nullptr, 4096, false, false, &error);
        const bool rejected = invalid == nullptr && error != nullptr;
        omnix_model_close(invalid);
        omnix_string_free(error);
        if (rejected) std::puts("Core C SDK loaded");
        return rejected ? 0 : 1;
    }
    if (argc != 2) {
        std::fputs("Usage: omnix-chat <model.litertlm> | --check\n", stderr);
        return 2;
    }
    const auto path = std::filesystem::absolute(argv[1]).u8string();
    const auto cache_directory = std::filesystem::temp_directory_path() / "omnix-sdk-example";
    std::filesystem::create_directories(cache_directory);
    const auto cache = cache_directory.u8string();
    std::unique_ptr<OmnixModel, decltype(&omnix_model_close)> model(
        omnix_model_open(reinterpret_cast<const char*>(path.c_str()),
                         reinterpret_cast<const char*>(cache.c_str()),
                         2048, false, false, &error),
        omnix_model_close);
    if (!model) return failure(error);

    std::unique_ptr<OmnixConversation, decltype(&omnix_conversation_close)> conversation(
        omnix_conversation_open(model.get(), nullptr, 48, &error),
        omnix_conversation_close);
    if (!conversation) return failure(error);

    std::unique_ptr<OmnixCancellation, decltype(&omnix_cancellation_free)> cancellation(
        omnix_cancellation_new(), omnix_cancellation_free);
    constexpr std::string_view prompt = "Reply in one sentence. What is a compiler?";
    const OmnixPart part{OMNIX_TEXT, reinterpret_cast<const uint8_t*>(prompt.data()), prompt.size()};
    const auto result = omnix_conversation_send(
        conversation.get(), &part, 1, cancellation.get(), print_delta, nullptr, &error);
    if (result == OMNIX_ERROR) return failure(error);
    std::puts("");
    return result == OMNIX_COMPLETED ? 0 : 3;
}
