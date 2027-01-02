/* Headless CLI oracle wrapper around upstream alicevision/CCTag (no OpenCV GUI hang). */

#include <cctag/CCTag.hpp>
#include <cctag/CCTagMarkersBank.hpp>
#include <cctag/Detection.hpp>
#include <cctag/Params.hpp>

#include <boost/ptr_container/ptr_list.hpp>
#include <opencv2/imgcodecs.hpp>

#include <cmath>
#include <cstdlib>
#include <iostream>
#include <string>

int main(int argc, char** argv) {
    int n_crowns = 3;
    int layers = -1;
    std::string image_path;

    for (int i = 1; i < argc; ++i) {
        const std::string arg = argv[i];
        if ((arg == "-n" || arg == "--nbrings") && i + 1 < argc) {
            n_crowns = std::atoi(argv[++i]);
        } else if ((arg == "-i" || arg == "--input") && i + 1 < argc) {
            image_path = argv[++i];
        } else if (arg == "--layers" && i + 1 < argc) {
            layers = std::atoi(argv[++i]);
        }
    }

    if (image_path.empty()) {
        std::cerr << "Usage: detection -n <3|4> -i <image_path> [--layers <L>]\n";
        return 2;
    }

    cv::Mat gray = cv::imread(image_path, cv::IMREAD_GRAYSCALE);
    if (gray.empty()) {
        std::cerr << "Failed to load image: " << image_path << "\n";
        return 1;
    }

    cctag::Parameters params(static_cast<std::size_t>(n_crowns));
    if (layers > 0) {
        params._numberOfMultiresLayers = static_cast<std::size_t>(layers);
        params._numberOfProcessedMultiresLayers = static_cast<std::size_t>(layers);
    }

    const cctag::CCTagMarkersBank bank(params._nCrowns);
    boost::ptr_list<cctag::CCTag> markers;
    cctag::cctagDetection(markers, 0, 0, gray, params, bank, true, nullptr);

    std::cout << "[";
    bool first = true;
    for (const cctag::CCTag& m : markers) {
        if (!first) {
            std::cout << ",";
        }
        first = false;
        const auto& outer = m.rescaledOuterEllipse();
        auto safe_f = [](float v) { return std::isfinite(v) ? v : 0.0f; };
        std::cout << "{\"id\":" << m.id()
                  << ",\"status\":" << m.getStatus()
                  << ",\"center\":{\"x\":" << safe_f(m.x()) << ",\"y\":" << safe_f(m.y()) << "}"
                  << ",\"level\":" << m.pyramidLevel()
                  << ",\"quality\":" << safe_f(m.quality())
                  << ",\"ellipses\":[{\"a\":" << safe_f(outer.a())
                  << ",\"b\":" << safe_f(outer.b())
                  << ",\"angle\":" << safe_f(outer.angle()) << "}]}";
    }
    std::cout << "]\n";
    return 0;
}
